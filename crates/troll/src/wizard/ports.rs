use std::{env, ops::RangeInclusive};

use troll_core::{
    DEFAULT_BIND, OperationError, Permanent, Policy, ProbeError, Refused, Registry, Role,
};
use troll_probe::{ListenerProbe, ProbeReport};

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
    pub(super) probe: &'a dyn ListenerProbe,
}

pub(super) enum AvailablePort<'a> {
    Free,
    Claimed { entry: &'a Permanent, running: bool },
}

impl Ports<'_> {
    fn reserved(&self, port: u16) -> bool {
        self.lease.contains(&port) || self.ephemeral.is_some_and(|range| range.contains(&port))
    }

    pub(super) fn suggest(&self, configured: Option<u16>) -> Result<u16, CliError> {
        let report = self.probe.report()?;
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
                if !self.reserved(port) && self.can_suggest(port, &report)? {
                    return Ok(port);
                }
            }
        }
        let start = configured.unwrap_or(DEFAULT_SERVICE_PORT);
        let candidates = (start..=u16::MAX).chain(DEFAULT_SERVICE_PORT..start);
        for port in candidates.filter(|port| !self.reserved(*port)) {
            if self.can_suggest(port, &report)? {
                return Ok(port);
            }
        }
        Err(CliError::NoServicePort(start.min(DEFAULT_SERVICE_PORT)))
    }

    fn can_suggest(&self, port: u16, report: &ProbeReport) -> Result<bool, CliError> {
        match self.check_with_report(port, report) {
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

    pub(super) fn check(&self, port: u16) -> Result<AvailablePort<'_>, CliError> {
        self.check_with_report(port, &self.probe.report()?)
    }

    fn check_with_report(
        &self,
        port: u16,
        report: &ProbeReport,
    ) -> Result<AvailablePort<'_>, CliError> {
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
        if report.unparsed_listening_ports.contains(&port) {
            return Err(CliError::ServicePortListening(port));
        }
        let mut listeners = report
            .listeners
            .iter()
            .filter(|socket| socket.port == port)
            .peekable();
        let running = listeners.peek().is_some();
        if running {
            let executable = env::current_exe().ok();
            if claim.is_none()
                || !listeners.all(|socket| {
                    !socket.owners.is_empty()
                        && socket.owners.iter().all(|owner| {
                            owner.name.as_deref() == Some(PROJECT)
                                || executable
                                    .as_ref()
                                    .is_some_and(|path| owner.exe.as_ref() == Some(path))
                        })
                })
            {
                return Err(CliError::ServicePortListening(port));
            }
        }
        if report.unreadable_rows != 0 {
            return Err(ProbeError::new(format!(
                "listener scan was incomplete ({} unreadable rows)",
                report.unreadable_rows
            ))
            .into());
        }
        Ok(match claim {
            Some(entry) => AvailablePort::Claimed { entry, running },
            None => AvailablePort::Free,
        })
    }
}
