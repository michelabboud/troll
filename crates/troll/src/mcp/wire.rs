//! Bounded stdio framing before rmcp erases duplicate keys and explicit nulls.
//! The SDK still negotiates versions, dispatches tools and owns cancellation.
use std::{
    collections::HashSet,
    fmt, io,
    sync::{Arc, Mutex},
    time::Duration,
};

use rmcp::{
    ErrorData,
    model::{
        ClientJsonRpcMessage as Incoming, ClientNotification, ClientRequest, ErrorCode, GetMeta,
        ProtocolVersion, RequestId, ServerJsonRpcMessage as Outgoing,
    },
};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, SeqAccess, Visitor},
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    sync::mpsc,
    time::timeout,
};

use super::{
    CliError, MAX_CALLS, PRIMARY_PROTOCOL_VERSION, SUPPORTED_PROTOCOL_VERSIONS, service_error,
};

// Clients send compact commands. Replies include both text and structured
// content and must accommodate a large registry. Queue only one per direction.
const MAX_REQUEST: u64 = 1024 * 1024;
const MAX_REPLY: usize = 8 * 1024 * 1024;
const WRITE_TIMEOUT: Duration = Duration::from_secs(5);
const BUSY: ErrorCode = ErrorCode(-32000);
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const SERVER_KEY: &str = "io.modelcontextprotocol/serverInfo";

type Pending = Arc<Mutex<HashSet<RequestId>>>;

pub(super) fn busy() -> ErrorData {
    ErrorData::new(BUSY, "too many in-flight requests", None)
}

pub(super) struct Transport {
    input: mpsc::Receiver<Incoming>,
    output: mpsc::Sender<Outgoing>,
    pending: Pending,
}

impl rmcp::transport::Transport<rmcp::RoleServer> for Transport {
    type Error = io::Error;

    async fn receive(&mut self) -> Option<Incoming> {
        self.input.recv().await
    }

    fn send(&mut self, message: Outgoing) -> impl Future<Output = io::Result<()>> + Send + 'static {
        let output = self.output.clone();
        let pending = self.pending.clone();
        async move {
            let id = match &message {
                Outgoing::Response(response) => Some(response.id.clone()),
                Outgoing::Error(error) => error.id.clone(),
                _ => None,
            };
            output
                .send(message)
                .await
                .map_err(|_| io::ErrorKind::BrokenPipe)?;
            if let Some(id) = id {
                pending.lock().expect("pending request set").remove(&id);
            }
            Ok(())
        }
    }

    async fn close(&mut self) -> io::Result<()> {
        self.input.close();
        Ok(())
    }
}

pub(super) async fn serve(publication: troll_core::PublicationGate) -> Result<(), CliError> {
    let (reader, writer) = rmcp::transport::stdio_pipes();
    let (requests, input) = mpsc::channel(1);
    let (output, replies) = mpsc::channel(1);
    let pending = Pending::default();
    let transport = Transport {
        input,
        output: output.clone(),
        pending: pending.clone(),
    };
    tokio::try_join!(
        super::serve_stdio(transport, publication),
        async {
            read_requests(reader, requests, output, pending)
                .await
                .map_err(|e| service_error("read MCP requests", e))
        },
        async {
            write_responses(writer, replies)
                .await
                .map_err(|e| service_error("write MCP responses", e))
        }
    )?;
    Ok(())
}

async fn write_responses(
    mut writer: impl AsyncWrite + Unpin,
    mut replies: mpsc::Receiver<Outgoing>,
) -> io::Result<()> {
    while let Some(reply) = replies.recv().await {
        let mut bytes = encode(reply)?;
        bytes.push(b'\n');
        // Stop the entire stream on a stalled partial write. Appending a
        // second response to a truncated frame would corrupt the connection.
        timeout(WRITE_TIMEOUT, async {
            writer.write_all(&bytes).await?;
            writer.flush().await
        })
        .await
        .map_err(|_| io::ErrorKind::TimedOut)??;
    }
    Ok(())
}

fn encode(reply: Outgoing) -> io::Result<Vec<u8>> {
    let mut value = serde_json::to_value(reply)?;
    if let Some(result) = value.get_mut("result")
        && result.get("resultType").is_some()
    {
        result["_meta"][SERVER_KEY] = json!({"name":"troll", "version":env!("CARGO_PKG_VERSION")});
    }
    let bytes = serde_json::to_vec(&value)?;
    if bytes.len() <= MAX_REPLY {
        return Ok(bytes);
    }
    let error = ErrorData::internal_error(
        "reply too large; inspect the registry before retrying a write",
        None,
    );
    let id = value
        .get("id")
        .and_then(|id| serde_json::from_value(id.clone()).ok());
    Ok(serde_json::to_vec(&Outgoing::error(error, id))?)
}

async fn read_requests(
    reader: impl AsyncRead + Unpin,
    requests: mpsc::Sender<Incoming>,
    replies: mpsc::Sender<Outgoing>,
    pending: Pending,
) -> io::Result<()> {
    let mut reader = BufReader::new(reader);
    let mut bytes = Vec::new();
    let mut selected = false;
    loop {
        bytes.clear();
        let mut bounded = (&mut reader).take(MAX_REQUEST + 1);
        let n = tokio::select! {
            _ = requests.closed() => return Ok(()),
            n = bounded.read_until(b'\n', &mut bytes) => n?,
        };
        if n == 0 {
            return Ok(());
        }
        if n as u64 > MAX_REQUEST {
            while !bytes.ends_with(b"\n") {
                bytes.clear();
                let mut chunk = (&mut reader).take(MAX_REQUEST);
                let size = tokio::select! {
                    _ = requests.closed() => return Ok(()),
                    size = chunk.read_until(b'\n', &mut bytes) => size?,
                };
                if size == 0 {
                    break;
                }
            }
            let error = ErrorData::invalid_request("request exceeds 1 MiB", None);
            replies
                .send(Outgoing::error(error, None))
                .await
                .map_err(|_| io::ErrorKind::BrokenPipe)?;
            continue;
        }
        if !bytes.ends_with(b"\n") {
            return Ok(());
        }
        let line = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        match decode(line, &pending, &mut selected) {
            Ok(Some(request)) => {
                if requests.send(request).await.is_err() {
                    return Ok(());
                }
            }
            Ok(None) => {}
            Err(error) => replies
                .send(*error)
                .await
                .map_err(|_| io::ErrorKind::BrokenPipe)?,
        }
    }
}

fn decode(
    line: &[u8],
    pending: &Pending,
    selected: &mut bool,
) -> Result<Option<Incoming>, Box<Outgoing>> {
    // Match the SDK's policy of ignoring non-JSON chatter on the pipe.
    let Ok(value) = serde_json::from_slice::<Value>(line) else {
        return Ok(None);
    };
    let id = value
        .get("id")
        .and_then(|id| serde_json::from_value::<RequestId>(id.clone()).ok());
    let reject = |error| Box::new(Outgoing::error(error, id.clone()));
    if serde_json::from_slice::<Unique>(line).is_err() {
        if id.is_none() {
            return Ok(None);
        }
        return Err(reject(ErrorData::invalid_params(
            "duplicate JSON key",
            None,
        )));
    }
    let method = value["method"].as_str();
    let params = &value["params"];
    if method == Some("tools/call")
        && id.is_some()
        && ["arguments", "requestState", "inputResponses"]
            .iter()
            .any(|key| params.get(*key).is_some_and(Value::is_null))
    {
        return Err(reject(ErrorData::invalid_params(
            "invalid tools/call parameters",
            None,
        )));
    }
    if method == Some("ping")
        && id.is_some()
        && let Some(version) = params["_meta"].get(VERSION_KEY)
    {
        let requested = serde_json::from_value::<ProtocolVersion>(version.clone())
            .map_err(|_| reject(ErrorData::invalid_params("invalid protocol version", None)))?;
        if !SUPPORTED_PROTOCOL_VERSIONS.contains(&requested) {
            return Err(reject(ErrorData::unsupported_protocol_version(
                requested,
                SUPPORTED_PROTOCOL_VERSIONS,
            )));
        }
        if requested == PRIMARY_PROTOCOL_VERSION {
            return Err(reject(ErrorData::new(
                ErrorCode::METHOD_NOT_FOUND,
                "ping",
                None,
            )));
        }
    }
    let message = match serde_json::from_slice::<Incoming>(line) {
        Ok(msg) => msg,
        Err(_) if id.is_none() && method.is_some_and(|name| name.starts_with("notifications/")) => {
            return Ok(None);
        }
        Err(_) => return Err(reject(ErrorData::invalid_request("Invalid request", None))),
    };
    if let Incoming::Notification(n) = &message
        && let ClientNotification::CancelledNotification(cancel) = &n.notification
    {
        // Discovery is synchronous and leaves the lifecycle undecided. A
        // cancellation for a completed probe must not end negotiation.
        if !*selected {
            return Ok(None);
        }
        if let Some(target) = &cancel.params.request_id {
            pending.lock().expect("pending request set").remove(target);
        }
    }
    if let Incoming::Request(req) = &message {
        let mut active = pending.lock().expect("pending request set");
        if active.contains(&req.id) {
            return Err(reject(ErrorData::invalid_request(
                "duplicate request ID",
                None,
            )));
        }
        if active.len() >= MAX_CALLS {
            return Err(reject(busy()));
        }
        active.insert(req.id.clone());
        let meta = req.request.get_meta();
        *selected |= match &req.request {
            ClientRequest::InitializeRequest(_) => true,
            ClientRequest::DiscoverRequest(_) | ClientRequest::PingRequest(_) => false,
            _ => {
                meta.missing_required_keys(&PRIMARY_PROTOCOL_VERSION)
                    .is_empty()
                    && meta
                        .protocol_version()
                        .is_some_and(|v| SUPPORTED_PROTOCOL_VERSIONS.contains(&v))
            }
        };
    }
    Ok(Some(message))
}

// Validate all object keys, including nested changes and escaped spellings,
// before materializing the SDK's maps. Scalars are already valid JSON.
struct Unique;
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Unique)
    }
}
impl<'de> Visitor<'de> for Unique {
    type Value = Self;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON with unique keys")
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self, M::Error> {
        let mut keys = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(serde::de::Error::custom("duplicate key"));
            }
            map.next_value::<Unique>()?;
        }
        Ok(self)
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Self, S::Error> {
        while seq.next_element::<Unique>()?.is_some() {}
        Ok(self)
    }
    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_requests_are_bounded_and_cancellation_reopens_admission() {
        let pending = Pending::default();
        let mut selected = true;
        let frame = |id| {
            serde_json::to_vec(&json!({"jsonrpc":"2.0","id":id,"method":"tools/list","params":{}}))
                .unwrap()
        };
        for id in 0..MAX_CALLS {
            assert!(
                decode(&frame(id), &pending, &mut selected)
                    .unwrap()
                    .is_some()
            );
        }
        let blocked = decode(&frame(MAX_CALLS), &pending, &mut selected).unwrap_err();
        assert!(matches!(*blocked, Outgoing::Error(ref e) if e.error.code==BUSY));
        decode(
            br#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":0}}"#,
            &pending,
            &mut selected,
        )
        .unwrap();
        assert!(
            decode(&frame(MAX_CALLS), &pending, &mut selected)
                .unwrap()
                .is_some()
        );
    }

    #[tokio::test]
    async fn blocked_output_cannot_hold_shutdown_forever() {
        let (writer, _ignored) = tokio::io::duplex(1);
        let (tx, rx) = mpsc::channel(1);
        tx.send(Outgoing::error(busy(), None)).await.unwrap();
        drop(tx);
        let error = timeout(
            WRITE_TIMEOUT + Duration::from_secs(3),
            write_responses(writer, rx),
        )
        .await
        .expect("blocked indefinitely")
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    }
}
