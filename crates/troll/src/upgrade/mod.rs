//! Explicit CLI-only upgrade. Nothing in the HTTP server or MCP dispatches this.
mod channel;
mod release;
mod service;

use crate::{commands::Context, error::CliError, output, platform};
use channel::Channel;

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) fn service_executable() -> io::Result<PathBuf> {
    let path = env::current_exe()?;
    if path.components().any(|part| part.as_os_str() == "Cellar") {
        channel::stable_brew_path(&path).map_err(io::Error::other)
    } else {
        Ok(path)
    }
}
use serde::Serialize;
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize)]
struct Report {
    schema: u32,
    status: &'static str,
    current: &'static str,
    latest: String,
    channel: Channel,
    executable: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    backup: Option<PathBuf>,
    restarted: bool,
}

pub(crate) fn run(check: bool, yes: bool, standalone: bool, json: bool) -> Result<(), CliError> {
    let report = upgrade(check, yes, standalone, json).map_err(CliError::Upgrade)?;
    output::write(json, &report, |out| {
        writeln!(
            out,
            "Troll {} · {:?} · {}",
            CURRENT,
            report.channel,
            report.executable.display()
        )?;
        match report.status {
            "current" => writeln!(
                out,
                "Already up to date. Latest public release: {}.",
                report.latest
            )?,
            "upgraded" => {
                writeln!(out, "Upgraded to {}. Executable verified.", report.latest)?;
                if report.restarted {
                    writeln!(out, "Managed service restarted and healthy.")?;
                }
                if let Some(path) = &report.backup {
                    writeln!(out, "Backup: {}", path.display())?;
                }
            }
            _ => writeln!(
                out,
                "Version {} available. Run troll upgrade{} --yes to install.",
                report.latest,
                if standalone { " --standalone" } else { "" }
            )?,
        }
        Ok(())
    })
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn upgrade(check: bool, yes: bool, standalone: bool, json: bool) -> Result<Report, String> {
    let exe = env::current_exe().and_then(fs::canonicalize).map_err(err)?;
    let channel = if standalone {
        channel::standalone(&exe)
    } else {
        channel::detect(&exe)
    }?;
    let latest = release::latest()?;
    let newer = release::version(&latest)? > release::version(CURRENT)?;
    let mut report = Report {
        schema: output::SCHEMA,
        status: if newer { "available" } else { "current" },
        current: CURRENT,
        latest,
        channel,
        executable: exe.clone(),
        backup: None,
        restarted: false,
    };
    if check || !newer {
        return Ok(report);
    }
    if !yes {
        if json || !io::stdin().is_terminal() || !io::stderr().is_terminal() {
            return Ok(report);
        }
        eprint!(
            "Upgrade {} ({channel:?}) from {CURRENT} to {}? A running managed Troll service will restart. [y/N] ",
            exe.display(),
            report.latest
        );
        io::stderr().flush().map_err(err)?;
        let mut input = String::new();
        io::stdin().read_line(&mut input).map_err(err)?;
        if !matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            return Ok(report);
        }
    }
    let state = platform::state_home().map_err(err)?;
    let upgrades = state.join("upgrades");
    platform::private_state_dir(&state).map_err(err)?;
    platform::private_state_dir(&upgrades).map_err(err)?;
    let _guard = lock(&upgrades.join("upgrade.lock"))?;
    verify(&exe, CURRENT)?;
    let running = service::detect(&exe)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(err)?
        .as_nanos();
    let backup = upgrades.join(format!("{CURRENT}-{stamp}"));
    fs::create_dir(&backup).map_err(err)?;
    let work = backup.join("stage");
    fs::create_dir(&work).map_err(err)?;
    let result = install(
        &exe,
        channel,
        &report.latest,
        &state,
        &backup,
        &work,
        running.as_ref(),
    );
    // Staging contains only our temporary downloads or package-manager build.
    // Keep the original snapshot separate even after a failed health check.
    if let Err(e) = fs::remove_dir_all(&work) {
        eprintln!("Staging cleanup failed for {}: {e}", work.display());
    }
    report.executable =
        result.map_err(|e| format!("{e} Upgrade directory: {}", backup.display()))?;
    report.backup = Some(backup);
    report.status = "upgraded";
    report.restarted = running.is_some();
    Ok(report)
}

fn install(
    exe: &Path,
    channel: Channel,
    version: &str,
    state: &Path,
    backup: &Path,
    work: &Path,
    running: Option<&service::Service>,
) -> Result<PathBuf, String> {
    let staged = channel.prepare(exe, work, version)?;
    verify(&staged, version)?;
    verify(exe, CURRENT)?;
    let original = backup.join(format!("troll{}", env::consts::EXE_SUFFIX));
    snapshot(exe, &original, true)?;
    backup_registry(backup, state)?;
    if service::detect(exe)?.is_some() != running.is_some() {
        return Err("Service state changed during preparation. Retry.".into());
    }
    let activate = |path: &Path, expected: &str| -> Result<(), String> {
        verify(path, expected)?;
        if let Some(service) = running {
            service.restart(expected)?;
        }
        Ok(())
    };
    let mut published = false;
    let result = channel.apply(exe, &staged, version).and_then(|installed| {
        published = true;
        activate(&installed, version)?;
        Ok(installed)
    });
    match result {
        Ok(installed) => Ok(installed),
        Err(failure) => {
            let note = channel.recovery_note(exe, &original);
            if !published
                && channel != Channel::Homebrew
                && fs::read(exe)
                    .is_ok_and(|bytes| fs::read(&original).is_ok_and(|old| old == bytes))
            {
                return Err(format!(
                    "Upgrade failed before replacement: {failure}.{note}"
                ));
            }
            let recovery = channel.rollback(exe, &original).and_then(|path| {
                if !published && channel == Channel::Homebrew {
                    verify(&path, CURRENT)
                } else {
                    activate(&path, CURRENT)
                }
            });
            match recovery {
                Ok(()) => Err(format!(
                    "Upgrade failed: {failure}. Rolled back and verified Troll {CURRENT}.{note}"
                )),
                Err(e) => Err(format!(
                    "Upgrade failed: {failure}. Rollback could not be verified: {e}. Original binary: {}.{note}",
                    original.display()
                )),
            }
        }
    }
}

fn verify(path: &Path, expected: &str) -> Result<(), String> {
    let executable = path.to_owned();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = Command::new(executable)
            .arg("--version")
            .stdin(Stdio::null())
            .output();
        let _ = send.send(result);
    });
    let out = receive
        .recv_timeout(std::time::Duration::from_secs(10))
        .map_err(|_| format!("version check timed out for {}", path.display()))?
        .map_err(|e| format!("cannot execute {}: {e}", path.display()))?;
    if !out.status.success()
        || String::from_utf8_lossy(&out.stdout).trim() != format!("troll {expected}")
    {
        return Err(format!(
            "{} failed version check for {expected}",
            path.display()
        ));
    }
    Ok(())
}

fn regular(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(true),
        Ok(_) => Err(format!("expected a regular file at {}", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("inspect {}: {e}", path.display())),
    }
}
fn lock(path: &Path) -> Result<File, String> {
    regular(path)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(err)?;
    file.try_lock()
        .map_err(|e| format!("cannot lock {}: {e}", path.display()))?;
    Ok(file)
}

fn snapshot(source: &Path, target: &Path, required: bool) -> Result<(), String> {
    if !regular(source)? {
        return if required {
            Err(format!("missing {}", source.display()))
        } else {
            Ok(())
        };
    }
    let mut input = File::open(source).map_err(err)?;
    let mut output = File::create_new(target).map_err(err)?;
    io::copy(&mut input, &mut output).map_err(err)?;
    output
        .set_permissions(input.metadata().map_err(err)?.permissions())
        .map_err(err)?;
    output.sync_all().map_err(err)?;
    if fs::read(source).map_err(err)? != fs::read(target).map_err(err)? {
        return Err(format!("backup mismatch: {}", source.display()));
    }
    Ok(())
}

fn backup_registry(backup: &Path, state: &Path) -> Result<(), String> {
    let context = Context::load().map_err(err)?;
    let home = context.config.registry_home;
    let config = platform::config_home().map_err(err)?.join("config.toml");
    snapshot(&config, &backup.join("config.toml"), false)?;
    snapshot(
        &state.join("access-policy.json"),
        &backup.join("access-policy.json"),
        false,
    )?;
    if home.try_exists().map_err(err)? {
        let _guard = lock(&home.join("registry.lock"))?;
        for name in ["registry.toml", "registry.toml.bak", "history.toml"] {
            snapshot(&home.join(name), &backup.join(name), false)?;
        }
    }
    #[cfg(unix)]
    File::open(backup).and_then(|f| f.sync_all()).map_err(err)?;
    Ok(())
}
