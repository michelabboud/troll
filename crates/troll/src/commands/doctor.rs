use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use serde::Serialize;
use time::OffsetDateTime;
use troll_core::{Config, DriftCounts, Store, StoreError, drift};
use troll_probe::ephemeral_range;

use crate::{
    error::CliError,
    output::{self, SCHEMA},
    platform,
};

#[derive(Serialize)]
struct Row {
    name: &'static str,
    status: &'static str,
    detail: String,
}
impl Row {
    fn new(name: &'static str, status: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            status,
            detail: detail.into().replace(['\n', '\r'], " "),
        }
    }
}
#[derive(Serialize)]
struct DoctorOutput {
    schema: u32,
    checks: Vec<Row>,
    counts: Option<DriftCounts>,
}

pub(super) fn run(json: bool) -> Result<i32, CliError> {
    let mut checks = Vec::new();
    let config = (|| {
        let home = platform::config_home().map_err(|e| e.to_string())?;
        let path = home.join("config.toml");
        let text = match fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        Config::parse(&home, &text, None).map_err(|e| e.to_string())
    })();
    checks.push(match &config {
        Ok(_) => Row::new("config", "ok", "configuration and policy valid"),
        Err(e) => Row::new("config", "failed", e),
    });
    let ephemeral = ephemeral_range();
    checks.push(match (&config, ephemeral) {
        (Err(_), _) => Row::new(
            "ranges sane",
            "warning",
            "configuration unavailable; overlap not checked",
        ),
        (Ok(_), None) => Row::new(
            "ranges sane",
            "warning",
            "could not read the system's ephemeral range; overlap not checked",
        ),
        (Ok(c), Some(range)) => match c.policy.validate(Some(range)) {
            Ok(()) => Row::new(
                "ranges sane",
                "ok",
                "lease and ephemeral ranges do not overlap",
            ),
            Err(e) => Row::new("ranges sane", "failed", e.to_string()),
        },
    });
    let mut registry = None;
    if let Ok(c) = &config {
        let home = &c.registry_home;
        if matches!(fs::metadata(home), Err(ref e) if e.kind() == io::ErrorKind::NotFound) {
            checks.push(Row::new(
                "registry readable",
                "ok",
                "empty, created on first write",
            ));
            registry = Some(Default::default());
            checks.push(Row::new(
                "locking self-test",
                "warning",
                "registry home does not exist yet",
            ));
            checks.push(Row::new(
                "hard links",
                "warning",
                "registry home does not exist yet",
            ));
        } else {
            match Store::new(home).load() {
                Ok(r) => {
                    let detail = if home.join("registry.toml").exists() {
                        "registry loaded and validated"
                    } else {
                        "empty, created on first write"
                    };
                    checks.push(Row::new("registry readable", "ok", detail));
                    registry = Some(r);
                }
                Err(StoreError::Locked { .. }) => checks.push(Row::new(
                    "registry readable",
                    "warning",
                    "registry lock is held; registry read skipped",
                )),
                Err(e) => checks.push(Row::new("registry readable", "failed", e.to_string())),
            }
            checks.push(match locking(home) {
                Ok(true) => Row::new(
                    "locking self-test",
                    "ok",
                    "independent handles exclude each other",
                ),
                Ok(false) => Row::new(
                    "locking self-test",
                    "warning",
                    "registry lock is held by another troll process; self-test skipped",
                ),
                Err(e) => Row::new("locking self-test", "failed", e),
            });
            checks.push(match hard_links(home) {
                Ok(()) => Row::new("hard links", "ok", "hard links work"),
                Err(e) => Row::new(
                    "hard links",
                    "failed",
                    format!("first registry write needs hard links: {e}"),
                ),
            });
        }
    } else {
        for name in ["registry readable", "locking self-test", "hard links"] {
            checks.push(Row::new(
                name,
                "warning",
                "configuration unavailable; check skipped",
            ));
        }
    }
    let scan = platform::probe().and_then(|p| p.report());
    checks.push(match &scan {
        Ok(r) if r.skipped_rows == 0 => Row::new("probe", "ok", "listener probe succeeded"),
        Ok(r) => Row::new(
            "probe",
            "warning",
            format!("{} malformed rows in /proc/net/tcp*", r.skipped_rows),
        ),
        Err(e) => Row::new("probe", "failed", e.to_string()),
    });
    checks.push(Row::new("service", "ok", "not built yet (task 3.1)"));
    let counts = match (registry, scan) {
        (Some(r), Ok(scan)) => {
            let pairs: Vec<_> = scan.listeners.iter().map(|s| (s.port, s.addr)).collect();
            Some(drift(&r, &pairs, OffsetDateTime::now_utc()).counts())
        }
        _ => None,
    };
    checks.push(match &counts {
        Some(c) => Row::new("drift counts", "ok", format!("{} listening unclaimed, {} claimed silent, {} leases expiring; see troll list --drift", c.listening_unclaimed, c.claimed_silent, c.leases_expiring)),
        None => Row::new("drift counts", "warning", "unavailable; see earlier checks"),
    });
    let failed = checks.iter().any(|r| r.status == "failed");
    let result = DoctorOutput {
        schema: SCHEMA,
        checks,
        counts,
    };
    output::write(json, &result, |out| {
        for row in &result.checks {
            writeln!(out, "{}: {} — {}", row.name, row.status, row.detail)?;
        }
        Ok(())
    })?;
    Ok(i32::from(failed))
}

fn locking(home: &Path) -> Result<bool, String> {
    let path = home.join("registry.lock");
    let metadata = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("registry lock is not a regular file".into());
    }
    let first = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    match first.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(false),
        Err(TryLockError::Error(e)) => {
            return Err(format!(
                "could not acquire registry lock for self-test: {e}"
            ));
        }
    }
    let second = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    match second.try_lock() {
        Err(TryLockError::WouldBlock) => Ok(true),
        Ok(()) => Err(
            "file locking does not work on this filesystem; do not keep the registry here".into(),
        ),
        Err(TryLockError::Error(e)) => Err(format!("could not test registry lock: {e}")),
    }
}

static SEQUENCE: AtomicU64 = AtomicU64::new(0);
fn hard_links(home: &Path) -> io::Result<()> {
    loop {
        let id = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let source = home.join(format!(".troll-doctor-{}-{id}", std::process::id()));
        let target = home.join(format!(".troll-doctor-{}-{id}.link", std::process::id()));
        let file = match File::create_new(&source) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        drop(file);
        let linked = fs::hard_link(&source, &target);
        let remove_target = if linked.is_ok() {
            fs::remove_file(&target)
        } else {
            Ok(())
        };
        let remove_source = fs::remove_file(&source);
        linked.and(remove_target).and(remove_source)?;
        return Ok(());
    }
}
