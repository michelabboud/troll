//! First-run configuration, with terminal input and activation kept injectable.

mod config;
#[path = "../../vendor/setup-wizard/src/display.rs"]
mod display;
mod ports;
mod prompt;
#[cfg(all(test, target_os = "linux"))]
mod tests;

use std::{
    io::{self, IsTerminal, Write},
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

use serde::Serialize;
use troll_core::{Config, Permanent, ProbeError, Registry, Store};
use troll_probe::LinuxProbe;

use crate::{
    cli::{ClaimArgs, Color, RoleArg},
    commands::{Context, registry::build_claim},
    error::CliError,
    output, platform,
    setup::{ServiceResult, Systemctl, SystemctlProcess, Unit},
};

use self::{
    display::WizardTheme,
    ports::{AvailablePort, Ports},
    prompt::{Defaults, Prompter, Terminal},
};

type EphemeralRange = Option<RangeInclusive<u16>>;

pub(crate) fn run(yes: bool, service: bool, json: bool, color: Color) -> Result<(), CliError> {
    if !yes && !io::stdin().is_terminal() {
        return Err(CliError::InitRequiresTerminal);
    }

    let init = Init {
        config_home: platform::config_home()?,
        state_home: platform::state_home()?,
        probe: platform::proc_probe(),
        read_range: &platform::setup_ephemeral_range,
        yes,
        service,
    };
    let result = if yes {
        init.run(&mut Defaults, &mut SystemctlProcess)?
    } else {
        let color = platform::use_color(color)
            && (!matches!(color, Color::Auto) || io::stderr().is_terminal());
        let mut prompter = Terminal {
            input: io::stdin().lock(),
            output: io::stderr().lock(),
            theme: WizardTheme::new(color, true),
        };
        init.run(&mut prompter, &mut SystemctlProcess)?
    };

    output::write(json, &result, |out| result.write_human(out))
}

struct Init<'a> {
    config_home: PathBuf,
    state_home: PathBuf,
    probe: LinuxProbe,
    read_range: &'a dyn Fn() -> Result<EphemeralRange, ProbeError>,
    yes: bool,
    service: bool,
}

#[derive(Clone, Copy)]
enum ServicePort {
    Selected(u16),
    Kept { running: u16 },
}

impl Init<'_> {
    fn run(
        &self,
        prompter: &mut dyn Prompter,
        runner: &mut dyn Systemctl,
    ) -> Result<InitResult, CliError> {
        let path = self.config_home.join(config::FILE_NAME);
        let mut result = InitResult::new(&path);
        if self.yes && config::exists(&path)? {
            result.config.status = "kept";
            if let Some(unit) = self.choose_unit(prompter)? {
                result.service = Some(unit.install(false)?);
            }
            return Ok(result);
        }

        let previous = config::read(&path)?;
        if previous.is_some() {
            result.config.status = "kept";
        }
        let mut config = Config::parse(&self.config_home, previous.as_deref().unwrap_or(""), None)
            .map_err(|error| CliError::Config(path.clone(), error))?;
        let homes = format!(
            "Configuration: {:?}\nRegistry: {:?}\nState: {:?}\nUse these locations?",
            self.config_home, config.registry_home, self.state_home
        );
        if !prompter.confirm("Registry home", &homes)? {
            return Ok(result.cancelled());
        }

        let ephemeral = self.ephemeral_range()?;
        let initial_range = config.policy.lease_range.clone();
        let range = format!("{}-{}", initial_range.start(), initial_range.end());
        let mut lease_detail = String::from("Enter an inclusive range as FIRST-LAST.");
        if let Some(range) = &ephemeral {
            lease_detail.push_str(&format!(
                " The kernel uses {}-{} for ephemeral ports.",
                range.start(),
                range.end()
            ));
        }
        let Some(range) = prompter.ask_text("Lease range", &lease_detail, &range)? else {
            return Ok(result.cancelled());
        };
        config.policy.lease_range = ports::parse_range(&range)?;
        ports::validate_range(&config.policy, ephemeral.as_ref())?;

        let registry = Store::new(&config.registry_home).load()?;
        let choices = self.service_ports(&config, &registry, ephemeral.as_ref())?;
        let Some(port) = self.choose_service_port(&choices, config.service_port, prompter)? else {
            return Ok(result.cancelled());
        };
        let choices = self.service_ports(&config, &registry, ephemeral.as_ref())?;
        let (service_port_detail, service_port) = match port {
            ServicePort::Selected(port) => {
                let action = match choices.check(port)? {
                    AvailablePort::Claimed { running: true, .. } => {
                        "reuse claim, running service keeps serving this port"
                    }
                    AvailablePort::Claimed { .. } => "reuse claim",
                    AvailablePort::Free => "create permanent claim",
                };
                (format!("{port} ({action})"), Some(port))
            }
            ServicePort::Kept { .. } => {
                let detail = match config.service_port {
                    Some(port) if choices.kept_claim(port).is_some() => {
                        format!("{port} (configured port and claim kept)")
                    }
                    Some(port) => format!("{port} (configured port kept)"),
                    None => "unset (kept)".to_owned(),
                };
                (detail, config.service_port)
            }
        };

        let unit = self.choose_unit(prompter)?;
        let enable = unit.is_some()
            && !self.yes
            && prompter.confirm(
                "Enable the service now",
                "Reload systemd and enable and start troll.service after writing the configuration?",
            )?;

        let updated =
            if config.policy.lease_range != initial_range || config.service_port != service_port {
                Some(config::render(&self.config_home, &config, service_port)?)
            } else {
                None
            };
        if let (Some(before), Some(after)) = (&previous, &updated)
            && !prompter.confirm(
                "Replace existing config.toml",
                &config::replacement_preview(&path, before, after),
            )?
        {
            return Ok(result.cancelled());
        }

        let mut summary = format!(
            "Configuration: {} {:?}\nLease range: {}-{}\nService port: {service_port_detail}\nSystemd user unit: {}\nEnable the service now: {}\n",
            if updated.is_some() { "write" } else { "keep" },
            path,
            config.policy.lease_range.start(),
            config.policy.lease_range.end(),
            unit.as_ref()
                .map_or_else(|| "skip".into(), |unit| format!("{:?}", unit.path)),
            if enable { "yes" } else { "no" },
        );
        if let ServicePort::Kept { running, .. } = port {
            summary.push_str(&ports::unknown_registry_note(running));
            summary.push('\n');
        } else if updated.is_some()
            && let Some(running) = choices.running_port()
        {
            summary.push_str(&format!(
                "The running service on port {running} keeps its startup settings until it is restarted.\n"
            ));
        }
        summary.push_str("Apply these settings?");
        if !prompter.confirm("Summary", &summary)? {
            return Ok(result.cancelled());
        }

        config.service_port = service_port;
        self.commit(
            &path,
            previous.as_deref(),
            updated.as_deref(),
            config,
            port,
            &mut result,
        )?;
        if let Some(unit) = unit {
            let mut service = unit.install(false)?;
            if enable {
                service.activate(runner);
            }
            result.service = Some(service);
        }
        Ok(result)
    }

    fn ephemeral_range(&self) -> Result<EphemeralRange, CliError> {
        (self.read_range)().map_err(CliError::EphemeralRange)
    }

    fn service_ports<'a>(
        &self,
        config: &'a Config,
        registry: &'a Registry,
        ephemeral: Option<&'a RangeInclusive<u16>>,
    ) -> Result<Ports<'a>, CliError> {
        Ports::scan(
            registry,
            &config.policy.lease_range,
            ephemeral,
            &self.state_home,
            &config.registry_home,
            &self.probe,
        )
    }

    fn choose_service_port(
        &self,
        choices: &Ports<'_>,
        configured: Option<u16>,
        prompter: &mut dyn Prompter,
    ) -> Result<Option<ServicePort>, CliError> {
        if let Some(running) = choices.unknown_registry_port() {
            let note = ports::unknown_registry_note(running);
            if self.yes {
                return Err(CliError::InvalidInit(note));
            }
            if let Some(port) = configured {
                let detail = format!("Keep the configured service port {port}. {note}");
                let Some(answer) = prompter.ask_text("Service port", &detail, &port.to_string())?
                else {
                    return Ok(None);
                };
                if answer.parse::<u16>() != Ok(port) {
                    return Err(CliError::InvalidInit(detail));
                }
            }
            return Ok(Some(ServicePort::Kept { running }));
        }

        let (default, detail) = match choices.suggest(configured) {
            Ok(port) => (
                port.to_string(),
                "Enter a port for the permanent troll serve claim.",
            ),
            Err(CliError::NoServicePort(_)) if !self.yes => (
                String::new(),
                "No automatic suggestion. Enter a port for the permanent troll serve claim.",
            ),
            Err(error) => return Err(error),
        };
        let mut detail = detail.to_owned();
        if let Some(port) = choices.other_registry_port() {
            detail.push_str(&format!(" {}.", CliError::OtherRegistryServicePort(port)));
        }
        let Some(answer) = prompter.ask_text("Service port", &detail, &default)? else {
            return Ok(None);
        };
        let port = answer.parse().map_err(|_| {
            CliError::InvalidInit("enter a service port from 1 through 65535".into())
        })?;
        Ok(Some(ServicePort::Selected(port)))
    }

    fn choose_unit(&self, prompter: &mut dyn Prompter) -> Result<Option<Unit>, CliError> {
        let selected = if self.yes {
            self.service
        } else {
            cfg!(target_os = "linux")
                && prompter.confirm(
                    "Background service",
                    "Write a systemd user unit for troll serve?",
                )?
        };
        if !selected {
            return Ok(None);
        }
        let unit = Unit::for_homes(&self.config_home, &self.state_home)?;
        unit.check()?;
        Ok(Some(unit))
    }

    fn commit(
        &self,
        path: &Path,
        previous: Option<&str>,
        updated: Option<&str>,
        config: Config,
        port: ServicePort,
        result: &mut InitResult,
    ) -> Result<(), CliError> {
        let _lock = platform::lock_setup_dir(&self.config_home).map_err(|error| {
            CliError::SetupIo(
                "lock the configuration directory",
                self.config_home.clone(),
                error,
            )
        })?;
        if self.yes && config::exists(path)? {
            // Another init or an editor wrote config after preview. --yes is
            // still a keep operation and must not create a different claim.
            result.config.status = "kept";
            return Ok(());
        }
        if config::read(path)?.as_deref() != previous {
            return Err(CliError::InitConfigChanged(path.to_owned()));
        }

        let ephemeral = self.ephemeral_range()?;
        ports::validate_range(&config.policy, ephemeral.as_ref())?;
        let registry = Store::new(&config.registry_home).load()?;
        let ports = self.service_ports(&config, &registry, ephemeral.as_ref())?;
        result.claim = match port {
            ServicePort::Kept { .. } => config
                .service_port
                .and_then(|port| ports.kept_claim(port))
                .map(|entry| ClaimResult {
                    status: "reused",
                    entry: entry.clone(),
                    running: false,
                }),
            ServicePort::Selected(port) => Some(match ports.check(port)? {
                AvailablePort::Claimed { entry, running } => ClaimResult {
                    status: "reused",
                    entry: entry.clone(),
                    running,
                },
                AvailablePort::Free => {
                    // The normal claim operation rechecks registry ownership
                    // under its store lock before making any registry changes.
                    let context = Context::from_config(config, self.probe.clone(), None);
                    let claim = build_claim(
                        &context,
                        ClaimArgs {
                            port,
                            project: ports::PROJECT.into(),
                            service: ports::SERVICE.into(),
                            bind: None,
                            role: RoleArg::Service,
                            container: None,
                            used_by: None,
                        },
                    )?;
                    ClaimResult {
                        status: "created",
                        entry: claim.entry,
                        running: false,
                    }
                }
            }),
        };

        if let Some(text) = updated {
            if config::read(path)?.as_deref() != previous {
                return Err(CliError::InitConfigChanged(path.to_owned()));
            }
            platform::write_setup_file(
                &self.config_home,
                config::FILE_NAME,
                text.as_bytes(),
                previous.is_some(),
            )
            .map_err(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists && previous.is_none() {
                    CliError::InitConfigChanged(path.to_owned())
                } else {
                    CliError::SetupIo("write the configuration", path.to_owned(), error)
                }
            })?;
            result.config.status = "written";
        }
        Ok(())
    }
}

#[derive(Serialize)]
struct InitResult {
    schema: u32,
    cancelled: bool,
    config: ConfigResult,
    claim: Option<ClaimResult>,
    service: Option<ServiceResult>,
}

#[derive(Serialize)]
struct ConfigResult {
    path: String,
    status: &'static str,
}

#[derive(Serialize)]
struct ClaimResult {
    status: &'static str,
    entry: Permanent,
    #[serde(skip)]
    running: bool,
}

impl InitResult {
    fn new(path: &Path) -> Self {
        Self {
            schema: output::SCHEMA,
            cancelled: false,
            config: ConfigResult {
                path: path.to_string_lossy().into_owned(),
                status: "skipped",
            },
            claim: None,
            service: None,
        }
    }

    fn cancelled(mut self) -> Self {
        self.cancelled = true;
        self
    }

    fn write_human(&self, out: &mut dyn Write) -> Result<(), CliError> {
        if self.cancelled {
            writeln!(out, "Setup cancelled.")?;
        }
        writeln!(
            out,
            "Configuration {:?}: {}.",
            self.config.path, self.config.status
        )?;
        if let Some(claim) = &self.claim {
            writeln!(
                out,
                "Service port {}: claim {}.",
                claim.entry.port, claim.status
            )?;
            if claim.running {
                writeln!(
                    out,
                    "The running service keeps serving port {}.",
                    claim.entry.port
                )?;
            }
        }
        if let Some(service) = &self.service {
            service.write_human(out)?;
        }
        Ok(())
    }
}
