use std::{fs, io, path::Path};

use troll_core::{Config, ProbeError, Store};
use troll_probe::{ClassifierConfig, LinuxProbe};

use crate::{cli::Command, error::CliError, platform};

mod doctor;
mod inspect;
mod list;
mod registry;
mod with;

struct Context {
    config: Config,
    store: Store,
    range_error: Option<ProbeError>,
}

impl Context {
    fn load() -> Result<Self, CliError> {
        let config_home = platform::config_home()?;
        let path = config_home.join("config.toml");
        let text = read_config(&path)?;
        let (range, range_error) = match platform::proc_probe().ephemeral_range() {
            Ok(range) => (range, None),
            Err(error) => (None, Some(error)),
        };
        let config = Config::parse(&config_home, &text, range)
            .map_err(|error| CliError::Config(path, error))?;
        let store = Store::new(&config.registry_home);
        Ok(Self {
            config,
            store,
            range_error,
        })
    }

    fn load_for_allocation() -> Result<Self, CliError> {
        let mut context = Self::load()?;
        if let Some(error) = context.range_error.take() {
            return Err(CliError::EphemeralRange(error));
        }
        Ok(context)
    }

    fn ensure_registry_home(&self) -> Result<(), CliError> {
        let home = &self.config.registry_home;
        fs::create_dir_all(home).map_err(|error| CliError::RegistryHome(home.clone(), error))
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

pub fn run(command: Command, json: bool) -> Result<i32, CliError> {
    match command {
        Command::Init => not_built("init", "3.4"),
        Command::Setup { .. } => not_built("setup", "3.4"),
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
        Command::Lease(args) => registry::lease(&Context::load_for_allocation()?, args, json),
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
