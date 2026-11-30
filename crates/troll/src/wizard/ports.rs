use std::ops::RangeInclusive;

use troll_core::{
    DEFAULT_BIND, ListenerCheck, OperationError, Permanent, Policy, Refused, Registry, Role,
};

use crate::error::CliError;

const FIRST_UNPRIVILEGED_PORT: u16 = 1024;
// The plan and existing CLI examples use this port for troll serve.
const DEFAULT_SERVICE_PORT: u16 = 8123;
pub(super) const PROJECT: &str = "troll";
pub(super) const SERVICE: &str = "troll serve";

pub(super) fn parse_range(answer: &str) -> Result<RangeInclusive<u16>, CliError> {
    let invalid = || CliError::InvalidInit("enter the lease range as FIRST-LAST".into());
    let (first, last) = answer.split_once('-').ok_or_else(invalid)?;
    let first = first.trim().parse().map_err(|_| invalid())?;
    let last = last.trim().parse().map_err(|_| invalid())?;
    Ok(first..=last)
}

pub(super) fn validate_range(
    policy: &Policy,
    ephemeral: Option<&RangeInclusive<u16>>,
) -> Result<(), CliError> {
    if !policy.lease_range.is_empty() && *policy.lease_range.start() < FIRST_UNPRIVILEGED_PORT {
        return Err(CliError::InvalidInit(format!(
            "lease range must start at port {FIRST_UNPRIVILEGED_PORT} or higher"
        )));
    }
    policy
        .validate(ephemeral.cloned())
        .map_err(|error| CliError::InvalidInit(format!("invalid lease range: {error}")))
}

fn is_service(entry: &Permanent) -> bool {
    entry.project == PROJECT
        && entry.service == SERVICE
        && entry.role == Role::Service
        && entry.bind == DEFAULT_BIND
}

pub(super) struct Ports<'a> {
    pub(super) registry: &'a Registry,
    pub(super) lease: &'a RangeInclusive<u16>,
    pub(super) ephemeral: Option<&'a RangeInclusive<u16>>,
    pub(super) probe: &'a dyn ListenerCheck,
}

impl Ports<'_> {
    fn reserved(&self, port: u16) -> bool {
        self.lease.contains(&port) || self.ephemeral.is_some_and(|range| range.contains(&port))
    }

    pub(super) fn suggest(&self, configured: Option<u16>) -> Result<u16, CliError> {
        if configured.is_none() {
            // Reuse a claim left by an interrupted init, including a port the
            // user entered explicitly before config.toml could be published.
            let mut own: Vec<_> = self
                .registry
                .permanent
                .iter()
                .filter(|entry| is_service(entry))
                .map(|entry| entry.port)
                .collect();
            own.sort_unstable();
            for port in own {
                if !self.reserved(port) && self.can_suggest(port)? {
                    return Ok(port);
                }
            }
        }
        let start = configured.unwrap_or(DEFAULT_SERVICE_PORT);
        for port in (start..=u16::MAX).filter(|port| !self.reserved(*port)) {
            if self.can_suggest(port)? {
                return Ok(port);
            }
        }
        Err(CliError::NoServicePort(start))
    }

    fn can_suggest(&self, port: u16) -> Result<bool, CliError> {
        match self.check(port) {
            Ok(_) => Ok(true),
            Err(
                CliError::ServicePortListening(_)
                | CliError::Operation(OperationError::Refused(
                    Refused::PortTaken { .. } | Refused::Ambiguous { .. },
                )),
            ) => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub(super) fn check(&self, port: u16) -> Result<Option<&Permanent>, CliError> {
        if port == 0 || self.reserved(port) {
            return Err(CliError::InvalidInit(format!(
                "service port {port} must be nonzero and outside the lease and ephemeral ranges"
            )));
        }

        let mut permanent = self
            .registry
            .permanent
            .iter()
            .filter(|entry| entry.port == port);
        let mut leases = self
            .registry
            .lease
            .iter()
            .filter(|entry| entry.port == port);
        let claim = permanent.next();
        let lease = leases.next();
        if permanent.next().is_some()
            || leases.next().is_some()
            || (claim.is_some() && lease.is_some())
        {
            return Err(CliError::Operation(Refused::Ambiguous { port }.into()));
        }
        if let Some(by) = claim
            .filter(|entry| !is_service(entry))
            .map(|entry| &entry.project)
            .or_else(|| lease.map(|entry| &entry.project))
        {
            return Err(CliError::Operation(
                Refused::PortTaken {
                    port,
                    by: by.clone(),
                }
                .into(),
            ));
        }
        if self.probe.is_listening(port)? {
            return Err(CliError::ServicePortListening(port));
        }
        Ok(claim)
    }
}
