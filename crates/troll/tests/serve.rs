#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{self, Receiver},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use rustix::process::{Pid, Signal, kill_process};
use serde_json::{Value, json};
use troll_core::Lease;
use troll_probe::LinuxProbe;

mod support;

const WAIT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(10);
const PORTS: &str = "/api/v1/ports";
const LEASES: &str = "/api/v1/leases";

struct Fixture(support::TempDir);

impl Fixture {
    fn new(extra_config: &str) -> Self {
        let dir = support::TempDir::new();
        let config = dir.path().join("config/troll");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("config.toml"),
            format!("registry_home = '../../registry'\n{extra_config}"),
        )
        .unwrap();
        Self(dir)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_troll"));
        command
            // Host runtime CLIs can initialize container storage under the fixture HOME.
            .env("PATH", self.0.path().join("no-runtimes"))
            .env("HOME", self.0.path().join("home"))
            .env("XDG_CONFIG_HOME", self.0.path().join("config"))
            .env("XDG_STATE_HOME", self.0.path().join("state"))
            .env("USER", "fixture-user")
            .env("TROLL_HOLDER", "serve-test")
            .env_remove("TROLL_TEST_PROC_ROOT")
            .env_remove("TROLL_TEST_SERVICE_LOCK_RETRY")
            .stdin(Stdio::null());
        command
    }

    fn token_path(&self) -> PathBuf {
        self.0.path().join("state/troll/serve.token")
    }

    fn status_path(&self) -> PathBuf {
        self.0.path().join("state/troll/serve.status")
    }

    fn start(&self, json: bool) -> Server {
        let mut command = self.command();
        command.args(["serve", "--port", "0"]);
        if json {
            command.arg("--json");
        }
        self.wait_until_listening(Running::start(command), json)
    }

    fn wait_until_listening(&self, process: Running, json: bool) -> Server {
        let line = process.next_line();
        let address = if json {
            let event: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(event["schema"], 1);
            assert_eq!(event["event"], "listening");
            event["addr"]
                .as_str()
                .unwrap()
                .parse::<SocketAddr>()
                .unwrap()
        } else {
            line.trim_end()
                .strip_prefix("troll serve listening on ")
                .expect("startup must announce the bound address")
                .parse::<SocketAddr>()
                .unwrap()
        };
        assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
        assert_ne!(address.port(), 0);
        let pid = process.child.id();
        let probe = LinuxProbe::new();
        let start_time = probe.process_start_time(pid).unwrap().unwrap();
        let boot_id = probe.boot_id().unwrap();
        let status: Value = serde_json::from_slice(&fs::read(self.status_path()).unwrap()).unwrap();
        let registry = self.0.path().join("registry");
        let registry_home = registry
            .canonicalize()
            .unwrap_or_else(|_| self.0.path().canonicalize().unwrap().join("registry"));
        assert_eq!(
            status,
            json!({"schema": 1, "pid": pid, "start_time": start_time, "boot_id": boot_id, "port": address.port(), "registry_home": registry_home})
        );
        let token = fs::read_to_string(self.token_path()).unwrap();
        assert_eq!(token.len(), 64);
        assert!(
            token
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        );
        Server {
            process,
            address,
            token,
        }
    }
}

struct Running {
    child: Child,
    lines: Receiver<String>,
    stderr: Option<JoinHandle<io::Result<String>>>,
}

impl Running {
    fn start(mut command: Command) -> Self {
        let mut child = command
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let reader = BufReader::new(child.stderr.take().unwrap());
        let (send, lines) = mpsc::channel();
        let stderr = thread::spawn(move || {
            let mut captured = String::new();
            for line in reader.lines() {
                let line = line?;
                captured.push_str(&line);
                captured.push('\n');
                let _ = send.send(line);
            }
            Ok(captured)
        });
        Self {
            child,
            lines,
            stderr: Some(stderr),
        }
    }

    fn next_line(&self) -> String {
        self.lines
            .recv_timeout(WAIT)
            .expect("no service stderr line")
    }

    fn terminate(&mut self) -> io::Result<()> {
        // Only signal the child owned by this test, while its PID is unreaped.
        if self.child.try_wait()?.is_none() {
            match kill_process(Pid::from_child(&self.child), Signal::TERM) {
                Ok(()) | Err(rustix::io::Errno::SRCH) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    fn wait(&mut self) -> Option<ExitStatus> {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            if start.elapsed() >= WAIT {
                return None;
            }
            thread::sleep(POLL);
        }
    }

    fn finish(mut self) -> (ExitStatus, String) {
        let exit = self.wait().expect("troll serve did not exit");
        let stderr = self.stderr.take().unwrap().join().unwrap().unwrap();
        (exit, stderr)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if self.stderr.is_some() && self.terminate().is_ok() {
            // Reap fixtures on assertion failure too.
            let _ = self.wait();
        }
    }
}

struct Server {
    process: Running,
    address: SocketAddr,
    token: String,
}

impl Server {
    fn request(
        &self,
        method: &str,
        path: &str,
        host: Option<&str>,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Reply {
        let Reply {
            status,
            headers,
            body,
        } = self.request_text(method, path, host, headers, body);
        Reply {
            status,
            headers,
            body: serde_json::from_str(&body).expect("response must be JSON"),
        }
    }

    fn request_text(
        &self,
        method: &str,
        path: &str,
        host: Option<&str>,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Reply<String> {
        let mut stream = TcpStream::connect_timeout(&self.address, WAIT).unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        stream.set_write_timeout(Some(WAIT)).unwrap();
        let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
        if let Some(host) = host {
            writeln_crlf(&mut request, "Host", host);
        }
        for &(name, value) in headers {
            writeln_crlf(&mut request, name, value);
        }
        writeln_crlf(&mut request, "Content-Length", &body.len().to_string());
        request.push_str("\r\n");
        request.push_str(body);
        stream.write_all(request.as_bytes()).unwrap();

        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        let (head, body) = response
            .split_once("\r\n\r\n")
            .expect("HTTP response headers");
        let mut lines = head.lines();
        let status = lines
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let headers = lines
            .map(|line| {
                let (name, value) = line.split_once(':').unwrap();
                (name.to_ascii_lowercase(), value.trim().to_owned())
            })
            .collect();
        Reply {
            status,
            headers,
            body: body.to_owned(),
        }
    }

    fn get(&self, path: &str) -> Reply {
        self.request("GET", path, Some(&self.address.to_string()), &[], "")
    }

    fn mutate(&self, method: &str, path: &str, body: &str) -> Reply {
        self.mutate_with_tag(method, path, body, None)
    }

    fn mutate_with_tag(&self, method: &str, path: &str, body: &str, tag: Option<&str>) -> Reply {
        let origin = format!("http://{}", self.address);
        let mut headers = vec![
            ("X-Troll-Token", self.token.as_str()),
            ("Origin", origin.as_str()),
            ("Content-Type", "application/json"),
        ];
        if let Some(tag) = tag {
            headers.push(("If-Match", tag));
        }
        self.request(
            method,
            path,
            Some(&self.address.to_string()),
            &headers,
            body,
        )
    }

    fn stop(mut self) -> String {
        self.process.terminate().unwrap();
        let (exit, stderr) = self.process.finish();
        assert_eq!(exit.code(), Some(0));
        assert!(
            !stderr.contains(&self.token),
            "service leaked its session token"
        );
        assert!(stderr.lines().any(|line| line == "troll serve stopped"));
        stderr
    }
}

fn writeln_crlf(line: &mut String, name: &str, value: &str) {
    use std::fmt::Write;
    write!(line, "{name}: {value}\r\n").unwrap();
}

struct Reply<T = Value> {
    status: u16,
    headers: Vec<(String, String)>,
    body: T,
}

impl<T> Reply<T> {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

impl Reply {
    fn success(self, status: u16) -> Value {
        assert_eq!(self.status, status);
        assert_eq!(self.body["schema"], 1);
        self.body
    }

    fn error(self, status: u16, kind: &str, code: u8) {
        assert_eq!(self.status, status);
        assert_eq!(self.body["schema"], 1);
        let error = &self.body["error"];
        assert_eq!(error["kind"], kind);
        assert_eq!(error["exit_code"], code);
        assert!(
            error["message"]
                .as_str()
                .is_some_and(|text| !text.is_empty())
        );
    }
}

#[test]
fn live_serve_delivers_the_host_guarded_page_and_assets() {
    let fixture = Fixture::new("");
    let server = fixture.start(false);
    let host = format!("localhost:{}", server.address.port());

    let page = server.request_text("GET", "/", Some(&host), &[], "");
    assert_eq!(page.status, 200);
    assert_eq!(
        page.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(page.header("cache-control"), Some("no-store"));
    assert_eq!(
        page.header("content-security-policy"),
        Some(concat!(
            "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; ",
            "img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
        )),
    );
    let dashboard_token = page
        .body
        .split(r#"<meta name="troll-token" content=""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    assert_eq!(dashboard_token.len(), 64);
    assert_ne!(dashboard_token, server.token);
    assert!(!page.body.contains(&server.token));
    assert!(page.body.contains(&server.address.to_string()));
    server
        .request("GET", "/", Some("unlisted.invalid"), &[], "")
        .error(403, "Forbidden", 3);

    for (path, content_type, content) in [
        ("/app.js", "text/javascript; charset=utf-8", "/api/v1/drift"),
        (
            "/actions.js",
            "text/javascript; charset=utf-8",
            "function startAction(",
        ),
        (
            "/style.css",
            "text/css; charset=utf-8",
            "prefers-color-scheme",
        ),
    ] {
        let asset = server.request_text("GET", path, Some(&host), &[], "");
        assert_eq!(asset.status, 200, "{path}");
        assert_eq!(asset.header("content-type"), Some(content_type));
        assert!(asset.body.contains(content));
    }
    server.stop();
}

#[test]
fn live_serve_guards_requests_and_manages_leases() {
    let fixture = Fixture::new("");
    let claim = fixture
        .command()
        .args([
            "claim",
            "8123",
            "--project",
            "demo",
            "--service",
            "permanent",
        ])
        .output()
        .unwrap();
    assert!(claim.status.success());
    let server = fixture.start(false);
    let host = server.address.to_string();

    for rejected_host in [None, Some("wrong.example")] {
        server
            .request("GET", "/healthz", rejected_host, &[], "")
            .error(403, "Forbidden", 3);
    }
    let localhost = format!("localhost:{}", server.address.port());
    assert_eq!(
        server
            .request("GET", "/healthz", Some(&localhost), &[], "")
            .success(200),
        json!({"schema": 1, "status": "ok"}),
    );
    let preflight = server.request(
        "OPTIONS",
        LEASES,
        Some(&host),
        &[
            ("Origin", "https://example.invalid"),
            ("Access-Control-Request-Method", "POST"),
        ],
        "",
    );
    assert!(
        !preflight
            .headers
            .iter()
            .any(|(name, _)| name.starts_with("access-control-"))
    );
    preflight.error(405, "MethodNotAllowed", 2);

    let body = r#"{"project":"demo","purpose":"test lease","duration":"10m"}"#;
    let origin = format!("http://{host}");
    server
        .request(
            "POST",
            LEASES,
            Some(&host),
            &[
                ("X-Troll-Token", &server.token),
                ("Content-Type", "application/json"),
            ],
            body,
        )
        .error(403, "Forbidden", 3);
    server
        .request(
            "POST",
            LEASES,
            Some(&host),
            &[("Origin", &origin), ("Content-Type", "application/json")],
            body,
        )
        .error(401, "Unauthorized", 3);
    server
        .request(
            "POST",
            LEASES,
            Some(&host),
            &[
                ("Origin", &origin),
                ("X-Troll-Token", &server.token),
                ("X-Troll-Token", &server.token),
                ("Content-Type", "application/json"),
            ],
            body,
        )
        .error(401, "Unauthorized", 3);
    server
        .request(
            "POST",
            LEASES,
            Some(&host),
            &[("Origin", &origin), ("X-Troll-Token", &server.token)],
            body,
        )
        .error(415, "UnsupportedMediaType", 2);
    server
        .request(
            "POST",
            LEASES,
            Some(&host),
            &[
                ("X-Troll-Token", &server.token),
                ("Content-Type", "application/problem+json"),
                ("Origin", &origin),
            ],
            body,
        )
        .error(415, "UnsupportedMediaType", 2);
    for malformed in ["{", r#"{"project":"demo","purpose":"test","typo":true}"#] {
        server
            .mutate("POST", LEASES, malformed)
            .error(400, "InvalidRequest", 2);
    }

    let mut lease = server.mutate("POST", LEASES, body).success(201);
    assert_eq!(
        lease.as_object_mut().unwrap().remove("schema"),
        Some(json!(1))
    );
    assert_eq!(lease["project"], "demo");
    assert_eq!(lease["holder"], "serve-test");
    let port = lease["port"].as_u64().unwrap();
    let port_url = format!("{PORTS}/{port}");
    let lease_url = format!("{LEASES}/{port}");
    let ports = server.get(PORTS).success(200);
    assert!(ports["complete"].is_boolean());
    assert!(ports["skipped_rows"].is_u64());
    assert_eq!(ports["leases"][0]["port"], port);
    assert!(lease["tag"].is_string());
    assert_eq!(ports["leases"][0]["tag"], lease["tag"]);
    assert_eq!(server.get(&port_url).success(200)["lease"], json!([lease]));
    let apps = server.get(&format!("{PORTS}?role=%61pp")).success(200);
    assert_eq!(apps["apps"][0]["port"], 8123);
    assert_eq!(apps["leases"], json!([]));
    assert!(server.get("/api/v1/drift").success(200)["counts"].is_object());

    let renewed = server
        .mutate(
            "POST",
            &format!("{lease_url}/renew"),
            r#"{"duration":"30m"}"#,
        )
        .success(200);
    assert_eq!(renewed["port"], port);
    assert_eq!(renewed["leased_at"], lease["leased_at"]);
    assert_ne!(renewed["expires_at"], lease["expires_at"]);
    let result = server
        .mutate("POST", "/api/v1/sweep", r#"{"dry_run":true}"#)
        .success(200);
    assert_eq!(result["dry_run"], true);
    assert_eq!(result["removed"], json!([]));

    server
        .request(
            "DELETE",
            &lease_url,
            Some(&host),
            &[("Origin", &origin)],
            "",
        )
        .error(401, "Unauthorized", 3);
    let removed = server.mutate("DELETE", &lease_url, "").success(200);
    assert_eq!(removed["tier"], "lease");
    assert_eq!(removed["port"], port);
    assert_eq!(server.get(PORTS).success(200)["leases"], json!([]));
    server
        .mutate("DELETE", &format!("{LEASES}/8123"), "")
        .error(404, "NotFound", 3);
    assert_eq!(
        server.get("/api/v1/ports/8123").success(200)["permanent"][0]["port"],
        8123
    );
    server.get("/missing").error(404, "NotFound", 3);

    // The logger must omit query parameters and redact a token even in a URL path.
    server.get("/healthz?marker=private-query").success(200);
    server
        .get(&format!("/{}", server.token))
        .error(404, "NotFound", 3);
    let stderr = server.stop();
    assert!(
        stderr
            .lines()
            .any(|line| line.starts_with("troll serve GET /healthz 200 "))
    );
    assert!(
        stderr
            .lines()
            .any(|line| line.starts_with("troll serve GET /[redacted] 404 "))
    );
    assert!(!stderr.contains("private-query"));
    assert!(fixture.token_path().is_file());
}

#[test]
fn live_serve_rejects_oversized_chunked_bodies_even_on_reads() {
    let fixture = Fixture::new("");
    let server = fixture.start(false);
    let stream = TcpStream::connect_timeout(&server.address, WAIT).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    stream.set_write_timeout(Some(WAIT)).unwrap();
    let mut stream = BufReader::new(stream);
    let data = "a".repeat(32 * 1024);
    write!(
        stream.get_mut(),
        "GET /healthz HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\
         Transfer-Encoding: chunked\r\n\r\n8000\r\n{data}\r\n8000\r\n{data}\r\n1\r\na\r\n0\r\n\r\n",
        server.address,
    )
    .unwrap();
    let mut status = String::new();
    stream.read_line(&mut status).unwrap();
    assert!(status.starts_with("HTTP/1.1 413 "), "{status}");
    server.stop();
}

#[test]
fn live_serve_refuses_stale_lease_mutations_and_preserves_the_lease() {
    let fixture = Fixture::new("");
    let server = fixture.start(false);
    let mut lease = server
        .mutate(
            "POST",
            LEASES,
            r#"{"project":"demo","purpose":"lease identity"}"#,
        )
        .success(201);
    lease.as_object_mut().unwrap().remove("schema");
    let mut entry = lease.clone();
    let tag = entry.as_object_mut().unwrap().remove("tag").unwrap();
    let entry: Lease = serde_json::from_value(entry).unwrap();
    assert_eq!(tag, entry.entry_tag());
    let port = lease["port"].as_u64().unwrap();
    let release = format!("{LEASES}/{port}");
    let renew = format!("{release}/renew");
    let stale = "2000-01-01T00:00:00Z";

    server
        .mutate(
            "POST",
            &renew,
            &json!({"leased_at": stale, "duration": "30m"}).to_string(),
        )
        .error(409, "Changed", 3);
    server
        .mutate("DELETE", &format!("{release}?leased_at={stale}"), "")
        .error(409, "Changed", 3);
    server
        .mutate("POST", &renew, r#"{"leased_at":null}"#)
        .error(400, "InvalidRequest", 2);
    server
        .mutate("DELETE", &format!("{release}?leased_at=wrong"), "")
        .error(400, "InvalidRequest", 2);
    assert_eq!(
        server.get(&format!("{PORTS}/{port}")).success(200)["lease"],
        json!([lease])
    );

    let leased_at = lease["leased_at"].as_str().unwrap();
    let mut renewed = server
        .mutate(
            "POST",
            &renew,
            &json!({"leased_at": leased_at, "duration": "30m"}).to_string(),
        )
        .success(200);
    assert_eq!(renewed["leased_at"], leased_at);
    assert_ne!(renewed["expires_at"], lease["expires_at"]);
    assert!(renewed["tag"].is_string());
    assert_ne!(renewed["tag"], tag);
    renewed.as_object_mut().unwrap().remove("schema");
    assert_eq!(
        server.get(&format!("{PORTS}/{port}")).success(200)["lease"],
        json!([renewed])
    );
    server
        .mutate("DELETE", &format!("{release}?leased_at={leased_at}"), "")
        .success(200);
    server.stop();
}

#[test]
fn live_serve_lease_release_checks_the_reviewed_entry_tag() {
    let fixture = Fixture::new("");
    let server = fixture.start(false);
    let created = server
        .mutate(
            "POST",
            LEASES,
            r#"{"project":"demo","purpose":"reviewed preview"}"#,
        )
        .success(201);
    let port = created["port"].as_u64().unwrap();
    let check_path = format!("{PORTS}/{port}");
    let lease_path = format!("{LEASES}/{port}");
    let read = server.get(&check_path).success(200);
    let reviewed_tag = read["lease"][0]["tag"].as_str().unwrap();
    let leased_at = read["lease"][0]["leased_at"].as_str().unwrap();
    let release_path = format!("{lease_path}?leased_at={leased_at}");

    let mut edited = server
        .mutate_with_tag(
            "PATCH",
            &lease_path,
            r#"{"purpose":"retasked preview"}"#,
            Some(reviewed_tag),
        )
        .success(200);
    let tag = edited["tag"].as_str().unwrap().to_owned();
    assert_eq!(edited["leased_at"], leased_at);
    assert_ne!(tag, reviewed_tag);
    edited.as_object_mut().unwrap().remove("schema");

    server
        .mutate_with_tag("DELETE", &release_path, "", Some(reviewed_tag))
        .error(412, "Stale", 3);
    assert_eq!(
        server.get(&check_path).success(200)["lease"],
        json!([edited])
    );

    let released = server
        .mutate_with_tag("DELETE", &release_path, "", Some(&format!("\"{tag}\"")))
        .success(200);
    assert_eq!(released["purpose"], "retasked preview");
    assert_eq!(server.get(&check_path).success(200)["lease"], json!([]));
    server.stop();
}

#[test]
fn live_serve_group_release_checks_the_reviewed_membership_tag() {
    let fixture = Fixture::new("");
    let server = fixture.start(false);
    let store = troll_core::Store::new(fixture.0.path().join("registry"));
    let created = server
        .mutate(
            "POST",
            LEASES,
            r#"{"project":"demo","purpose":"stack preview","group":["web","db"]}"#,
        )
        .success(201);
    let group = created["group"].as_str().unwrap();
    let group_path = format!("/api/v1/lease-groups/{group}");
    assert!(created["group_tag"].is_string());
    let renewed = server
        .mutate(
            "POST",
            &format!("{group_path}/renew"),
            r#"{"duration":"30m"}"#,
        )
        .success(200);

    let list = server.get(PORTS).success(200);
    let members = list["leases"].as_array().unwrap();
    assert_eq!(members.len(), 2);
    let reviewed_tag = members[0]["group_tag"].as_str().unwrap();
    assert_eq!(members[1]["group_tag"], reviewed_tag);
    assert_eq!(renewed["group_tag"], reviewed_tag);
    assert_ne!(created["group_tag"], reviewed_tag);

    let removed_port = members[0]["port"].as_u64().unwrap();
    server
        .mutate("DELETE", &format!("{LEASES}/{removed_port}"), "")
        .success(200);
    let before = store.load().unwrap().lease;
    let list = server.get(PORTS).success(200);
    let current = list["leases"].as_array().unwrap();
    assert_eq!(current.len(), 1);
    let current_tag = current[0]["group_tag"].as_str().unwrap();
    assert_ne!(current_tag, reviewed_tag);

    server
        .mutate_with_tag("DELETE", &group_path, "", Some(reviewed_tag))
        .error(412, "Stale", 3);
    assert_eq!(store.load().unwrap().lease, before);

    let released = server
        .mutate_with_tag("DELETE", &group_path, "", Some(current_tag))
        .success(200);
    let removed: Vec<Lease> = serde_json::from_value(released["leases"].clone()).unwrap();
    assert_eq!(removed, before);
    assert!(store.load().unwrap().lease.is_empty());
    server.stop();
}

#[cfg(debug_assertions)]
#[test]
fn live_serve_starts_after_brief_service_lock_contention() {
    use std::os::unix::fs::DirBuilderExt;

    let fixture = Fixture::new("");
    let state_dir = fixture.0.path().join("state/troll");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&state_dir)
        .unwrap();
    let lock = fs::File::create_new(state_dir.join("serve.lock")).unwrap();
    lock.try_lock().unwrap();
    let mut command = fixture.command();
    command
        .args(["serve", "--port", "0"])
        .env("TROLL_TEST_SERVICE_LOCK_RETRY", "1");
    let process = Running::start(command);
    // The debug hook emits this line only after try_lock returns WouldBlock.
    assert_eq!(process.next_line(), "troll test: serve.lock is busy");
    drop(lock);
    let server = fixture.wait_until_listening(process, false);
    server.get("/healthz").success(200);
    server.stop();
    assert!(!fixture.status_path().exists());
}

#[test]
fn live_serve_refuses_a_second_listener_without_replacing_the_token() {
    let fixture = Fixture::new("");
    let server = fixture.start(false);
    let status = fs::read(fixture.status_path()).unwrap();
    let mut command = fixture.command();
    command.args(["serve", "--port", "0"]);
    let (exit, stderr) = Running::start(command).finish();
    assert_eq!(exit.code(), Some(1));
    assert!(stderr.contains("another troll serve is already running"));
    assert!(!stderr.contains("listening on"));

    let persisted = fs::read_to_string(fixture.token_path()).unwrap();
    assert!(persisted == server.token, "the session token was replaced");
    assert_eq!(fs::read(fixture.status_path()).unwrap(), status);
    server
        .mutate("POST", "/api/v1/sweep", r#"{"dry_run":true}"#)
        .success(200);
    server.stop();
}

#[test]
fn live_serve_status_records_the_canonical_registry_home_from_startup() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new("");
    let root = fixture.0.path();
    let actual_home = root.join("actual-registry");
    fs::create_dir(&actual_home).unwrap();
    symlink(&actual_home, root.join("registry")).unwrap();
    let server = fixture.start(false);
    let config = root.join("config/troll/config.toml");
    fs::write(config, "registry_home = '../../other-registry'\n").unwrap();
    let status: Value = serde_json::from_slice(&fs::read(fixture.status_path()).unwrap()).unwrap();
    assert_eq!(status["schema"], 1);
    assert_eq!(status["port"], server.address.port());
    assert_eq!(
        status["registry_home"],
        json!(actual_home.canonicalize().unwrap())
    );
    let other = root.join("other-registry");
    fs::create_dir(&other).unwrap();
    fs::remove_file(root.join("registry")).unwrap();
    symlink(&other, root.join("registry")).unwrap();
    let body = r#"{"project":"fixture","purpose":"recovery","request_id":"123456789abcdef0123456789abcdef0"}"#;
    let original = server.mutate("POST", LEASES, body).success(201);
    assert_eq!(original, server.mutate("POST", LEASES, body).success(201));
    assert!(actual_home.join("registry.toml").is_file());
    assert!(!other.join("registry.toml").exists());
    server.stop();
}

#[test]
fn live_serve_exits_when_a_stalled_request_reaches_the_drain_deadline() {
    let fixture = Fixture::new("");
    let server = fixture.start(false);
    let stream = TcpStream::connect_timeout(&server.address, WAIT).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    stream.set_write_timeout(Some(WAIT)).unwrap();
    let mut stream = BufReader::new(stream);
    write!(
        stream.get_mut(),
        "POST {LEASES} HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nX-Troll-Token: {}\r\n\
         Content-Type: application/json\r\nContent-Length: 10\r\nExpect: 100-continue\r\n\r\n",
        server.token,
        address = server.address,
    )
    .unwrap();
    // The interim response confirms the handler is waiting for the body.
    let mut line = String::new();
    stream.read_line(&mut line).unwrap();
    assert_eq!(line.trim_end(), "HTTP/1.1 100 Continue");
    let stderr = server.stop();
    assert!(
        stderr
            .lines()
            .any(|line| line == "troll serve drain deadline reached after 10s")
    );
    drop(stream);
}

#[test]
fn live_serve_refuses_non_loopback_before_listening() {
    let fixture = Fixture::new("");
    let mut command = fixture.command();
    command.args(["serve", "--port", "0", "--bind", "0.0.0.0"]);
    let (exit, stderr) = Running::start(command).finish();
    assert_eq!(exit.code(), Some(2));
    assert!(stderr.contains("only supports --bind 127.0.0.1"));
    assert!(!stderr.contains("listening on"));
    assert!(!fixture.token_path().exists());
    assert!(!fixture.status_path().exists());
}

#[test]
fn live_serve_announces_json_and_sweeps_expired_leases() {
    let fixture = Fixture::new("service_port = 8123\nsweep_interval = '2s'\n");
    let started = Instant::now();
    let server = fixture.start(true);
    let lease = server
        .mutate(
            "POST",
            LEASES,
            r#"{"project":"demo","purpose":"short lease","duration":"1s"}"#,
        )
        .success(201);
    let port = lease["port"].as_u64().unwrap();
    let deadline = Instant::now() + WAIT;
    let mut first_sweep = true;
    loop {
        assert!(
            Instant::now() < deadline,
            "periodic sweep did not remove the expired lease"
        );
        let line = server.process.next_line();
        if line.starts_with("troll serve sweep ") && first_sweep {
            assert!(started.elapsed() >= Duration::from_secs(2));
            first_sweep = false;
        }
        if line == "troll serve sweep removed=1 kept_overdue=0 kept_unknown=0" {
            break;
        }
    }
    assert_eq!(
        server.get(&format!("{PORTS}/{port}")).success(200)["lease"],
        json!([])
    );
    server.stop();
}
