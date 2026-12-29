//! Lost-reply recovery. The registry remains the only source of lease data.

use time::SignedDuration;

use crate::{
    Clock, DEFAULT_BIND, Lease, LeaseGroup, LeaseRequest, OperationError, Registry, Store,
    UpdateError, store::Receipt,
};

const REQUEST_ID_LEN: usize = 32;

pub(crate) struct Recovery<'a> {
    id: &'a str,
    pool: Option<&'a str>,
    request: LeaseRequest,
    components: Vec<String>,
    duration: SignedDuration,
    clock: &'a dyn Clock,
}

impl<'a> Recovery<'a> {
    pub(crate) fn new(
        id: Option<&'a str>,
        pool: Option<&'a str>,
        request: &LeaseRequest,
        components: &[String],
        duration: SignedDuration,
        clock: &'a dyn Clock,
    ) -> Result<Option<Self>, OperationError> {
        let Some(id) = id else { return Ok(None) };
        if id.len() != REQUEST_ID_LEN
            || !id
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err(OperationError::InvalidRequest(
                "request ID must be 32 lowercase hexadecimal characters".into(),
            ));
        }
        Ok(Some(Self {
            id,
            pool,
            request: request.clone(),
            components: components.to_vec(),
            duration,
            clock,
        }))
    }

    // The first tag locates the allocation. The second binds the whole set
    // and the parts of the request which cannot be read back from a lease.
    // Like If-Match, these tags detect changes within a trusted registry home.
    fn receipt(&self, members: &[Lease]) -> String {
        let fields = [
            format!("request:{}", self.id),
            format!("explicit-duration:{}", self.request.duration.is_some()),
            format!("explicit-bind:{}", self.request.bind.is_some()),
        ];
        let tag = Registry::group_tag(
            fields
                .into_iter()
                .chain(self.pool.map(|pool| format!("pool:{pool}")))
                .chain(members.iter().map(Lease::entry_tag)),
        );
        format!("v1 {} {tag}\n", members[0].entry_tag())
    }

    fn replay(&self, registry: &Registry, bytes: &[u8]) -> Option<Vec<Lease>> {
        let text = std::str::from_utf8(bytes).ok()?;
        let (first_tag, _) = text.strip_prefix("v1 ")?.split_once(' ')?;
        let mut matches = registry
            .lease
            .iter()
            .filter(|entry| entry.entry_tag() == first_tag);
        let first = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        let members = match &first.group {
            None if self.components.is_empty() => vec![first.clone()],
            Some(group) if !self.components.is_empty() => {
                // Both contiguous and fragmented allocations assign ports in
                // ascending order. Registry row order need not stay the same.
                let mut entries: Vec<_> = registry
                    .lease
                    .iter()
                    .filter(|entry| entry.group.as_ref() == Some(group))
                    .cloned()
                    .collect();
                entries.sort_unstable_by_key(|entry| entry.port);
                if entries
                    .iter()
                    .map(|entry| entry.component.as_ref())
                    .ne(self.components.iter().map(Some))
                {
                    return None;
                }
                entries
            }
            _ => return None,
        };
        let now = self.clock.now();
        let request = &self.request;
        if self.receipt(&members).as_bytes() != bytes
            || members.iter().any(|entry| {
                entry.expires_at <= now
                    || entry.expires_at - entry.leased_at != self.duration
                    || entry.protocol != request.protocol
                    || entry.bind != request.bind.unwrap_or(DEFAULT_BIND)
                    || entry.project != request.project
                    || entry.purpose != request.purpose
                    || entry.holder != request.holder
                    || entry.holder_pid != request.holder_pid
            })
        {
            return None;
        }
        Some(members)
    }
}

fn conflict() -> OperationError {
    OperationError::InvalidRequest(
        "request ID cannot be replayed: verify the original request, current leases and history before retrying".into(),
    )
}

impl Receipt<Lease, OperationError> for Recovery<'_> {
    fn filename(&self) -> String {
        format!(".troll-lease-{}.receipt", self.id)
    }

    fn describe(&self, result: &Lease) -> String {
        self.receipt(std::slice::from_ref(result))
    }

    fn recover(&self, registry: &Registry, bytes: &[u8]) -> Result<Lease, OperationError> {
        self.replay(registry, bytes)
            .and_then(|mut leases| leases.pop())
            .ok_or_else(conflict)
    }
}

impl Receipt<LeaseGroup, OperationError> for Recovery<'_> {
    fn filename(&self) -> String {
        <Self as Receipt<Lease, OperationError>>::filename(self)
    }

    fn describe(&self, result: &LeaseGroup) -> String {
        self.receipt(&result.leases)
    }

    fn recover(&self, registry: &Registry, bytes: &[u8]) -> Result<LeaseGroup, OperationError> {
        let leases = self.replay(registry, bytes).ok_or_else(conflict)?;
        let group = leases[0].group.clone().ok_or_else(conflict)?;
        let contiguous = leases
            .windows(2)
            .all(|pair| pair[0].port.checked_add(1) == Some(pair[1].port));
        Ok(LeaseGroup {
            group,
            leases,
            contiguous,
        })
    }
}

pub(crate) fn allocate<T>(
    store: &Store,
    recovery: Option<Recovery<'_>>,
    change: impl FnOnce(&mut Registry) -> Result<T, OperationError>,
) -> Result<T, UpdateError<OperationError>>
where
    for<'a> Recovery<'a>: Receipt<T, OperationError>,
{
    store.update_with_receipt(
        recovery
            .as_ref()
            .map(|key| key as &dyn Receipt<T, OperationError>),
        change,
    )
}
