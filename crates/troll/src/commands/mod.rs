use std::{fs, io, path::Path};

use troll_core::{Config, OperationError, ProbeError, Store, StoreError, UpdateError};
use troll_probe::{ClassifierConfig, LinuxProbe};

use crate::{
    cli::{Color, Command, Integration},
    error::CliError,
    mcp, platform, serve, setup, wizard,
};

pub(crate) mod app;
mod doctor;
pub(crate) mod edit;
mod import;
pub(crate) mod inspect;
pub(crate) mod list;
pub(crate) mod registry;
pub(crate) mod timestamp;
mod with;
pub(crate) mod zone;

pub(crate) struct Context {
    pub(crate) config: Config,
    store: Store,
    probe: LinuxProbe,
    range_error: Option<ProbeError>,
}

impl Context {
    pub(crate) fn load() -> Result<Self, CliError> {
        Self::load_from(&platform::config_home()?, platform::proc_probe())
    }

    pub(crate) fn load_from(config_home: &Path, probe: LinuxProbe) -> Result<Self, CliError> {
        let path = config_home.join("config.toml");
        let text = read_config(&path)?;
        let (range, range_error) = match probe.ephemeral_range() {
            Ok(range) => (range, None),
            Err(error) => (None, Some(error)),
        };
        let config = Config::parse(config_home, &text, range)
            .map_err(|error| CliError::Config(path, error))?;
        Ok(Self::from_config(config, probe, range_error))
    }

    pub(crate) fn from_config(
        config: Config,
        probe: LinuxProbe,
        range_error: Option<ProbeError>,
    ) -> Self {
        let store = Store::new(&config.registry_home);
        Self {
            config,
            store,
            probe,
            range_error,
        }
    }

    fn load_for_allocation() -> Result<Self, CliError> {
        let context = Self::load()?;
        context.require_ephemeral_range()?;
        Ok(context)
    }

    fn require_ephemeral_range(&self) -> Result<(), CliError> {
        match &self.range_error {
            Some(error) => Err(CliError::EphemeralRange(error.clone())),
            None => Ok(()),
        }
    }

    fn probe(&self) -> Result<&LinuxProbe, ProbeError> {
        platform::require_listener_probe(&self.probe)?;
        Ok(&self.probe)
    }

    fn ensure_registry_home(&self) -> Result<(), CliError> {
        let home = &self.config.registry_home;
        fs::create_dir_all(home).map_err(|error| CliError::RegistryHome(home.clone(), error))
    }

    fn mutation_result<T>(
        &self,
        result: Result<T, UpdateError<OperationError>>,
    ) -> Result<T, CliError> {
        match result {
            // The store reports both invalid input after a change and invalid
            // persisted data with the same error. Re-read only on that error.
            Err(UpdateError::Store(StoreError::Invalid { path, source })) => {
                if self.store.load().is_ok() {
                    Err(CliError::invalid_request(source.to_string()))
                } else {
                    Err(StoreError::Invalid { path, source }.into())
                }
            }
            result => Ok(result?),
        }
    }

    fn classifier(&self, probe: &LinuxProbe) -> Result<ClassifierConfig, ProbeError> {
        let mut classifier = ClassifierConfig::new(probe.current_uid()?);
        if let Some(roots) = &self.config.project_roots {
            classifier.project_roots.clone_from(roots);
        }
        if let Some(patterns) = &self.config.third_party {
            classifier.third_party.clone_from(patterns);
        }
        Ok(classifier)
    }
}

fn read_config(path: &Path) -> Result<String, CliError> {
    let result = match fs::symlink_metadata(path) {
        Ok(_) => fs::read_to_string(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(String::new()),
        Err(error) => Err(error),
    };
    result.map_err(|error| CliError::ReadConfig(path.to_owned(), error))
}

pub fn run(command: Command, json: bool, color: Color) -> Result<i32, CliError> {
    match command {
        Command::Init { yes, service } => wizard::run(yes, service, json, color),
        Command::Setup { integration } => match integration {
            Integration::Claude { force } => setup::plugins::run("claude", force, json),
            Integration::Codex { force } => setup::plugins::run("codex", force, json),
            Integration::Service { force } => setup::run(force, json),
        },
        Command::Doctor => return doctor::run(json),
        Command::With {
            project,
            purpose,
            command,
        } => {
            return with::run(
                &Context::load_for_allocation()?,
                project,
                purpose,
                &command,
                json,
            );
        }
        Command::ImportLegacy { dir, apply, .. } => {
            return import::run(&Context::load()?, &dir, apply, json);
        }
        Command::Serve { port, bind } => serve::run(port, bind, json),
        Command::Mcp => mcp::run(),
        Command::List {
            drift: true,
            kind,
            role,
        } => list::run(
            &Context::load()?,
            kind.map(Into::into),
            role.map(Into::into),
            json,
        ),
        Command::Claim(args) => registry::claim(&Context::load()?, args, json),
        Command::Edit { port, changes } => edit::run_edit(&Context::load()?, port, changes, json),
        Command::Lease { args, group } => registry::lease(&Context::load()?, args, group, json),
        Command::LeaseEdit {
            port,
            tag,
            purpose,
            duration,
        } => edit::run_lease_edit(
            &Context::load()?,
            port,
            tag.as_deref(),
            purpose,
            duration,
            json,
        ),
        Command::Renew { target, duration } => {
            registry::renew(&Context::load()?, target, duration, json)
        }
        Command::Release {
            target,
            force_shared,
        } => registry::release(&Context::load()?, target, force_shared, json),
        Command::Zone { action } => zone::run(&Context::load()?, action, json),
        Command::App { action } => app::run(&Context::load()?, action, json),
        Command::Env { app } => app::env(&Context::load()?, &app, json),
        Command::Check { port } => inspect::check(&Context::load()?, port, json),
        Command::List {
            kind,
            role,
            drift: false,
        } => inspect::list(
            &Context::load()?,
            kind.map(Into::into),
            role.map(Into::into),
            json,
        ),
        Command::Sweep { dry_run } => registry::sweep(&Context::load()?, dry_run, json),
    }?;
    Ok(0)
}
