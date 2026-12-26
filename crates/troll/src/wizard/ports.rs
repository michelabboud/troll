use std::{ops::RangeInclusive, path::Path};

use troll_core::{
    Config, DEFAULT_BIND, OperationError, Permanent, Policy, ProbeError, Refused, Registry, Role,
};
use troll_probe::{ListenerProbe, ProbeReport, SystemProbe};

use crate::{
    error::CliError,
    serve::status::{FILE_NAME, ServiceStatus},
};

const FIRST_UNPRIVILEGED_PORT: u16 = 1024;
// A local preference: 7201 reads like TROL.
const DEFAULT_SERVICE_PORT: u16 = 7201;
pub(super) const PROJECT: &str = "troll";
pub(super) const SERVICE: &str = "troll serve";

pub(super) fn parse_range(answer: &str, name: &str) -> Result<RangeInclusive<u16>, CliError> {
    let invalid = || CliError::InvalidInit(format!("enter the {name} range as FIRST-LAST"));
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

pub(super) fn check_zone(registry: &Registry, port: u16) -> Result<(), CliError> {
    if let Some(label) = registry.zone_for(port) {
        return Err(zone_refusal(port, label));
    }
    Ok(())
}

pub(super) fn zone_refusal(port: u16, label: &str) -> CliError {
    CliError::Operation(
        Refused::InZone {
            port,
            label: label.to_owned(),
        }
        .into(),
    )
}

fn is_service(entry: &Permanent) -> bool {
    entry.project == PROJECT
        && entry.service == SERVICE
        && entry.role == Role::Service
        && entry.bind == DEFAULT_BIND
}

pub(super) struct Ports<'a> {
    registry: &'a Registry,
    lease: &'a RangeInclusive<u16>,
    ephemeral: Option<&'a RangeInclusive<u16>>,
    report: ProbeReport,
    running_service: Option<RunningService>,
}

#[derive(Clone, Copy)]
pub(super) struct RunningService {
    pub(super) port: u16,
    pid: u32,
    matches_registry: Option<bool>,
}

impl RunningService {
    pub(super) fn read(
        state_home: &Path,
        registry_home: &Path,
        probe: &SystemProbe,
    ) -> Option<Self> {
        let status = ServiceStatus::read(&state_home.join(FILE_NAME))
            .ok()
            .flatten()?;
        Some(Self {
            port: status.live_port(probe).ok().flatten()?,
            pid: status.pid(),
            matches_registry: status.matches_registry(registry_home),
        })
    }

    pub(super) fn owns_listeners(self, report: &ProbeReport) -> bool {
        if report.unparsed_listening_ports.contains(&self.port) {
            return false;
        }
        let mut listeners = report
            .listeners
            .iter()
            .filter(|socket| socket.port == self.port)
            .peekable();
        listeners.peek().is_some()
            && listeners.all(|socket| {
                !socket.owners.is_empty() && socket.owners.iter().all(|owner| owner.pid == self.pid)
            })
    }

    pub(super) fn has_claim(self, registry: &Registry) -> bool {
        registry
            .permanent
            .iter()
            .any(|entry| entry.port == self.port && is_service(entry))
    }

    pub(super) fn unknown_identity(self) -> Option<CliError> {
        self.matches_registry
            .is_none()
            .then_some(CliError::ServiceIdentityUnknown {
                port: self.port,
                pid: self.pid,
            })
    }
}

pub(super) enum AvailablePort<'a> {
    Free,
    Claimed { entry: &'a Permanent, running: bool },
}

impl<'a> Ports<'a> {
    pub(super) fn scan(
        registry: &'a Registry,
        config: &'a Config,
        ephemeral: Option<&'a RangeInclusive<u16>>,
        state_home: &Path,
        probe: &SystemProbe,
    ) -> Result<Self, CliError> {
        let report = probe.report()?;
        if report.skipped_rows != 0 {
            return Err(ProbeError::new(format!(
                "listener scan was incomplete ({} skipped rows)",
                report.skipped_rows
            ))
            .into());
        }
        let running_service = RunningService::read(state_home, &config.registry_home, probe)
            .filter(|service| service.owns_listeners(&report));
        let lease = &config.policy.lease_range;
        if let Some(service) = running_service {
            if let Some(error) = service.unknown_identity()
                && (config.service_port == Some(service.port) || service.has_claim(registry))
            {
                return Err(error);
            }
            if lease.contains(&service.port) {
                return Err(CliError::InvalidInit(format!(
                    "the lease range includes running service port {}. Choose a different lease range.",
                    service.port
                )));
            }
        }
        Ok(Self {
            registry,
            lease,
            ephemeral,
            report,
            running_service,
        })
    }

    pub(super) fn running_port(&self) -> Option<u16> {
        self.running_service.map(|service| service.port)
    }

    pub(super) fn other_registry_port(&self) -> Option<u16> {
        self.running_service
            .filter(|service| service.matches_registry == Some(false))
            .map(|service| service.port)
    }

    pub(super) fn zone_for(&self, port: u16) -> Option<&str> {
        self.registry.zone_for(port)
    }

    fn reserved(&self, port: u16) -> bool {
        self.lease.contains(&port) || self.ephemeral.is_some_and(|range| range.contains(&port))
    }

    pub(super) fn suggest(&self, configured: Option<u16>) -> Result<u16, CliError> {
        if configured.is_none() {
            if let Some(port) = self.running_port()
                && !self.reserved(port)
                && self.can_suggest(port)?
            {
                return Ok(port);
            }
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
        let candidates = (start..=u16::MAX).chain(DEFAULT_SERVICE_PORT..start);
        for port in candidates.filter(|port| !self.reserved(*port)) {
            if self.can_suggest(port)? {
                return Ok(port);
            }
        }
        Err(CliError::NoServicePort(start.min(DEFAULT_SERVICE_PORT)))
    }

    fn can_suggest(&self, port: u16) -> Result<bool, CliError> {
        match self.check(port) {
            Ok(_) => Ok(true),
            Err(
                CliError::ServicePortListening(_)
                | CliError::OtherRegistryServicePort(_)
                | CliError::Operation(OperationError::Refused(
                    Refused::PortTaken { .. } | Refused::Ambiguous { .. } | Refused::InZone { .. },
                )),
            ) => Ok(false),
            Err(error) => Err(error),
        }
    }

    pub(super) fn check(&self, port: u16) -> Result<AvailablePort<'_>, CliError> {
        check_zone(self.registry, port)?;
        if let Some(service) = self.running_service.filter(|service| service.port == port)
            && let Some(error) = service.unknown_identity()
        {
            return Err(error);
        }
        if port == 0 || self.reserved(port) {
            return Err(CliError::InvalidInit(format!(
                "service port {port} must be nonzero and outside the lease and ephemeral ranges"
            )));
        }

        if self.other_registry_port() == Some(port) {
            return Err(CliError::OtherRegistryServicePort(port));
        }
        let claim = self.service_claim(port)?;
        let running = self.running_port() == Some(port) && claim.is_some();
        if !running
            && (self.report.unparsed_listening_ports.contains(&port)
                || self
                    .report
                    .listeners
                    .iter()
                    .any(|socket| socket.port == port))
        {
            return Err(CliError::ServicePortListening(port));
        }
        if self.report.unreadable_rows != 0 {
            return Err(ProbeError::new(format!(
                "listener scan was incomplete ({} unreadable rows)",
                self.report.unreadable_rows
            ))
            .into());
        }
        Ok(match claim {
            Some(entry) => AvailablePort::Claimed { entry, running },
            None => AvailablePort::Free,
        })
    }

    fn service_claim(&self, port: u16) -> Result<Option<&Permanent>, CliError> {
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
        Ok(claim)
    }
}
