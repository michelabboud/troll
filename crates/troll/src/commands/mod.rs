use std::{fs, io};

use troll_core::{Config, ProbeError, Store};
use troll_probe::{ClassifierConfig, LinuxProbe, ephemeral_range};

use crate::{cli::Command, error::CliError, platform};

mod doctor;
mod inspect;
mod list;
mod registry;
mod with;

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

pub fn run(command: Command, json: bool) -> Result<i32, CliError> {
    match command {
        Command::Init => not_built("init", "3.4"),
        Command::Setup { .. } => not_built("setup", "3.4"),
        Command::Doctor => return doctor::run(json),
        Command::With {
            project,
            purpose,
            command,
        } => return with::run(&Context::load()?, project, purpose, &command, json),
        Command::ImportLegacy { .. } => not_built("import-legacy", "4.1"),
        Command::Serve { .. } => not_built("serve", "3.1"),
        Command::Mcp => not_built("mcp", "3.3"),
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
        Command::Lease(args) => registry::lease(&Context::load()?, args, json),
        Command::Renew { port, duration } => {
            registry::renew(&Context::load()?, port, duration, json)
        }
        Command::Release { port, force_shared } => {
            registry::release(&Context::load()?, port, force_shared, json)
        }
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

fn not_built(command: &'static str, task: &'static str) -> Result<(), CliError> {
    Err(CliError::NotBuilt { command, task })
}
