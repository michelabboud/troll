use std::{fs, io};

use troll_core::{Config, ProbeError, Store};
use troll_probe::{ClassifierConfig, LinuxProbe, ephemeral_range};

use crate::{cli::Command, error::CliError, platform};

mod inspect;
mod registry;

struct Context {
    config: Config,
    store: Store,
}

impl Context {
    fn load() -> Result<Self, CliError> {
        let config_home = platform::config_home()?;
        let path = config_home.join("config.toml");
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(CliError::ReadConfig(path, error)),
        };
        let config = Config::parse(&config_home, &text, ephemeral_range())
            .map_err(|error| CliError::Config(path, error))?;
        fs::create_dir_all(&config.registry_home)
            .map_err(|error| CliError::RegistryHome(config.registry_home.clone(), error))?;
        let store = Store::new(&config.registry_home);
        Ok(Self { config, store })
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

pub fn run(command: Command, json: bool) -> Result<(), CliError> {
    let (command, task) = match command {
        Command::Init => ("init", "3.4"),
        Command::Setup { .. } => ("setup", "3.4"),
        Command::Doctor => ("doctor", "2.4"),
        Command::With { .. } => ("with", "2.3"),
        Command::ImportLegacy { .. } => ("import-legacy", "4.1"),
        Command::Serve { .. } => ("serve", "3.1"),
        Command::Mcp => ("mcp", "3.3"),
        Command::List { drift: true, .. } => ("list --drift", "2.4"),
        Command::Claim(args) => return registry::claim(&Context::load()?, args, json),
        Command::Lease(args) => return registry::lease(&Context::load()?, args, json),
        Command::Renew { port, duration } => {
            return registry::renew(&Context::load()?, port, duration, json);
        }
        Command::Release { port, force_shared } => {
            return registry::release(&Context::load()?, port, force_shared, json);
        }
        Command::Check { port } => return inspect::check(&Context::load()?, port, json),
        Command::List {
            kind,
            role,
            drift: false,
        } => {
            return inspect::list(
                &Context::load()?,
                kind.map(Into::into),
                role.map(Into::into),
                json,
            );
        }
        Command::Sweep { dry_run } => return registry::sweep(&Context::load()?, dry_run, json),
    };
    Err(CliError::NotBuilt { command, task })
}
