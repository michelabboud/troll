//! Identify the running installation, not whichever binary happens to be first on PATH.
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde::Serialize;
use serde_json::Value;

const FORMULA: &str = "michelabboud/troll/troll";
const BINARY: &str = if cfg!(windows) { "troll.exe" } else { "troll" };

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Channel {
    Cargo,
    Homebrew,
    Standalone,
}

fn parent(path: &Path) -> Result<&Path, String> {
    path.parent()
        .ok_or_else(|| format!("invalid installation path: {}", path.display()))
}

fn canonical(path: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(path).map_err(|err| format!("resolve {}: {err}", path.display()))
}

fn executable(exe: &Path) -> Result<(), String> {
    if exe.file_name().is_none_or(|name| name != BINARY) || !exe.is_file() || canonical(exe)? != exe
    {
        return Err(format!("expected a canonical {BINARY} executable path"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let uid = crate::platform::proc_probe()
            .current_uid()
            .map_err(|e| e.to_string())?;
        for path in [exe, parent(exe)?] {
            let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
            if metadata.uid() != uid || metadata.mode() & 0o022 != 0 {
                return Err(format!(
                    "unsafe ownership or write access on {}",
                    path.display()
                ));
            }
        }
    }
    Ok(())
}

const CARGO_ORIGIN: &str = "cargo-origin.txt";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

fn cargo_registration(root: &Path, version: &str) -> Result<bool, String> {
    Ok(cargo_origin(root, version)?.is_some())
}

// Keep only a source classification. A Cargo git URL can contain credentials.
fn cargo_origin(root: &Path, version: &str) -> Result<Option<&'static str>, String> {
    let file = root.join(".crates2.json");
    if !file.try_exists().map_err(|e| e.to_string())? {
        if root
            .join(".crates.toml")
            .try_exists()
            .map_err(|e| e.to_string())?
        {
            return Err("Cargo metadata incomplete. Use Cargo to repair the installation.".into());
        }
        return Ok(None);
    }
    let bytes = fs::read(&file).map_err(|e| format!("read {}: {e}", file.display()))?;
    let data: Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("read Cargo metadata: {e}"))?;
    let installs = data["installs"]
        .as_object()
        .ok_or("missing Cargo installs table")?;
    let mut owners = installs.iter().filter(|(_, pkg)| {
        pkg["bins"]
            .as_array()
            .is_some_and(|bins| bins.iter().any(|name| name == BINARY))
    });
    let owner = owners
        .next()
        .filter(|(name, _)| name.starts_with(&format!("troll {version} (")));
    let Some((name, _)) = owner.filter(|_| owners.next().is_none()) else {
        return Err("Cargo registration does not uniquely match this Troll version.".into());
    };
    Ok(Some(
        if name.ends_with("(registry+https://github.com/rust-lang/crates.io-index)") {
            "crates.io"
        } else if name.contains("(path+file:") {
            "local-path"
        } else {
            "custom-source"
        },
    ))
}

fn configured_dir(name: &str, fallback: &str, suffix: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .or_else(|| env::var_os(fallback).map(|home| PathBuf::from(home).join(suffix)))
        .filter(|p| p.is_absolute())
        .and_then(|p| fs::canonicalize(p).ok())
}

fn managed(exe: &Path) -> Result<Option<Channel>, String> {
    executable(exe)?;
    let bin = parent(exe)?;
    if exe.components().any(|c| c.as_os_str() == "Cellar") {
        let prefix = brew_prefix(exe)?;
        if canonical(&prefix.join("bin/troll"))? != exe
            || canonical(&prefix.join("opt/troll/bin/troll"))? != exe
        {
            return Err("This Homebrew keg is not the linked Troll version.".into());
        }
        return Ok(Some(Channel::Homebrew));
    }
    #[cfg(windows)]
    let home = "USERPROFILE";
    #[cfg(not(windows))]
    let home = "HOME";
    if bin.ends_with("bin") {
        let root = parent(bin)?;
        if cargo_registration(root, env!("CARGO_PKG_VERSION"))? {
            return Ok(Some(Channel::Cargo));
        }
        if root.ends_with(".cargo")
            || configured_dir("CARGO_HOME", home, ".cargo").as_deref() == Some(root)
            || configured_dir("CARGO_INSTALL_ROOT", home, ".cargo").as_deref() == Some(root)
        {
            return Err("Cannot verify Cargo ownership of this executable.".into());
        }
    }
    if exe.components().any(|c| {
        matches!(
            c.as_os_str().to_str(),
            Some("WinGet" | "scoop" | "chocolatey" | "nix" | "target")
        )
    }) || ["/usr", "/bin", "/sbin", "/opt/homebrew", "/home/linuxbrew"]
        .iter()
        .any(|p| exe.starts_with(p))
    {
        return Err("Unsupported system, package-managed or development executable.".into());
    }
    Ok(None)
}

pub(super) fn standalone(exe: &Path) -> Result<Channel, String> {
    if managed(exe)?.is_some() {
        return Err("--standalone cannot override package ownership".into());
    }
    Ok(Channel::Standalone)
}

pub(super) fn detect(exe: &Path) -> Result<Channel, String> {
    if let Some(channel) = managed(exe)? {
        return Ok(channel);
    }
    #[cfg(windows)]
    let default = ("LOCALAPPDATA", "Programs/troll");
    #[cfg(not(windows))]
    let default = ("HOME", ".local/bin");
    if configured_dir("TROLL_INSTALL_DIR", default.0, default.1).as_deref() == exe.parent() {
        return Ok(Channel::Standalone);
    }
    Err("Unknown installation. Use --standalone only for a manually installed Troll binary.".into())
}

fn run(cmd: &mut Command) -> Result<Vec<u8>, String> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    let result = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("run {program}: {err}"))?;
    if !result.status.success() {
        return Err(format!(
            "{program} failed ({}). Check the package manager and its configured source.",
            result.status
        ));
    }
    Ok(result.stdout)
}

fn brew() -> Command {
    let mut cmd = Command::new("brew");
    cmd.env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
        .env("HOMEBREW_NO_INSTALLED_DEPENDENTS_CHECK", "1");
    cmd
}

fn brew_path(option: &str) -> Result<PathBuf, String> {
    let text = String::from_utf8(run(brew().arg(option))?).map_err(|e| e.to_string())?;
    let path = Path::new(text.trim());
    if !path.is_absolute() {
        return Err("Invalid Homebrew path".into());
    }
    canonical(path)
}

fn brew_prefix(exe: &Path) -> Result<PathBuf, String> {
    let keg = parent(parent(exe)?)?;
    if !exe.ends_with("bin/troll")
        || parent(keg)? != brew_path("--cellar")?.join("troll")
        || !keg.join("INSTALL_RECEIPT.json").is_file()
    {
        return Err("Cannot verify Troll Homebrew keg".into());
    }
    brew_path("--prefix")
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) fn stable_brew_path(exe: &Path) -> Result<PathBuf, String> {
    let opt = brew_prefix(exe)?.join("opt/troll/bin/troll");
    if canonical(&opt)? != exe {
        return Err("Homebrew opt path does not resolve to this Troll executable".into());
    }
    Ok(opt)
}

fn verify_formula(version: &str) -> Result<(), String> {
    let bytes = run(brew().args(["info", "--json=v2", "--formula", FORMULA]))?;
    let info: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let formula = &info["formulae"][0];
    if formula["full_name"] != FORMULA || formula["versions"]["stable"] != version {
        return Err(format!(
            "Homebrew formula does not offer Troll {version}. Run brew update and check again."
        ));
    }
    Ok(())
}

fn cargo_install(root: &Path, target: &Path, version: &str, offline: bool) -> Result<(), String> {
    let mut cmd = Command::new("cargo");
    cmd.args([
        "install",
        "--locked",
        "--registry",
        "crates-io",
        "--version",
        &format!("={version}"),
        "--bin",
        "troll",
        "--root",
    ])
    .arg(root)
    .arg("--target-dir")
    .arg(target);
    if offline {
        cmd.args(["--offline", "--force"]);
    }
    run(cmd.arg("troll"))?;
    if !cargo_registration(root, version)? {
        return Err("Cargo did not record the requested installation".into());
    }
    Ok(())
}

fn io_problem(err: io::Error) -> String {
    format!("install Troll: {err}")
}

#[cfg(windows)]
fn displace(exe: &Path) -> Result<PathBuf, String> {
    let displaced = parent(exe)?.join(format!(
        ".troll-{}-{}.old",
        std::process::id(),
        getrandom::u64().map_err(|e| e.to_string())?
    ));
    fs::rename(exe, &displaced).map_err(io_problem)?;
    Ok(displaced)
}

fn replace(exe: &Path, source: &Path) -> Result<(), String> {
    // Stage on the destination volume, even when the backup is on a different filesystem.
    let incoming = parent(exe)?.join(format!(
        ".troll-{}-{}.incoming",
        std::process::id(),
        getrandom::u64().map_err(|e| e.to_string())?
    ));
    let mut input = fs::File::open(source).map_err(io_problem)?;
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut output = options.open(&incoming).map_err(io_problem)?;
    io::copy(&mut input, &mut output).map_err(io_problem)?;
    output.flush().map_err(io_problem)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = match exe.metadata() {
            Ok(meta) => meta.permissions().mode() & 0o755,
            Err(e) if e.kind() == io::ErrorKind::NotFound => 0o700,
            Err(e) => return Err(io_problem(e)),
        };
        output
            .set_permissions(fs::Permissions::from_mode(mode))
            .map_err(io_problem)?;
    }
    output.sync_all().map_err(io_problem)?;
    drop(output);
    #[cfg(unix)]
    fs::rename(&incoming, exe).map_err(io_problem)?;
    #[cfg(windows)]
    {
        // A running Windows image can be renamed, but may not be overwritten.
        let displaced = if exe.try_exists().map_err(io_problem)? {
            Some(displace(exe)?)
        } else {
            None
        };
        if let Err(err) = fs::rename(&incoming, exe) {
            if let Some(displaced) = displaced {
                fs::rename(&displaced, exe).map_err(|restore| {
                    format!(
                        "publish failed: {err}, restore {} failed: {restore}",
                        displaced.display()
                    )
                })?;
            }
            return Err(io_problem(err));
        }
    }
    Ok(())
}

#[cfg(unix)]
fn relink_keg(prefix: &Path, exe: &Path, backup: &Path) -> Result<(), String> {
    use std::os::unix::fs::symlink;
    let old_keg = parent(parent(exe)?)?;
    let rack = parent(old_keg)?;
    if fs::read(exe).map_err(io_problem)? != fs::read(backup).map_err(io_problem)? {
        return Err("Old Homebrew keg changed, refusing to relink.".into());
    }
    // Only restore links to a sibling Troll keg. Never overwrite an ordinary file.
    let mut changes = Vec::new();
    for (name, original) in [("opt/troll", old_keg), ("bin/troll", exe)] {
        let path = prefix.join(name);
        if path.is_symlink() || path.try_exists().map_err(io_problem)? {
            if !path.is_symlink() {
                return Err(format!("{} is not a symlink", path.display()));
            }
            let linked = canonical(&path)?;
            if linked == original {
                continue;
            }
            let keg = if name == "bin/troll" {
                if !linked.ends_with("bin/troll") {
                    return Err("Unexpected Homebrew executable".into());
                }
                parent(parent(&linked)?)?
            } else {
                &linked
            };
            if parent(keg)? != rack || !keg.join("INSTALL_RECEIPT.json").is_file() {
                return Err("Unexpected Homebrew link target".into());
            }
        }
        changes.push((path, original));
    }
    for (path, original) in changes {
        let tmp = parent(&path)?.join(format!(".troll-{}.link", std::process::id()));
        symlink(original, &tmp).map_err(io_problem)?;
        fs::rename(tmp, path).map_err(io_problem)?;
    }
    Ok(())
}

impl Channel {
    pub(super) fn prepare(self, exe: &Path, work: &Path, version: &str) -> Result<PathBuf, String> {
        match self {
            Self::Cargo => {
                let origin = cargo_origin(parent(parent(exe)?)?, CURRENT)?
                    .ok_or("Cargo registration disappeared")?;
                let mut receipt =
                    fs::File::create_new(parent(work)?.join(CARGO_ORIGIN)).map_err(io_problem)?;
                receipt.write_all(origin.as_bytes()).map_err(io_problem)?;
                receipt.sync_all().map_err(io_problem)?;
                let root = work.join("cargo");
                cargo_install(&root, &work.join("build"), version, false)?;
                Ok(root.join("bin").join(BINARY))
            }
            Self::Homebrew => {
                run(brew().args(["fetch", "--formula", FORMULA]))?;
                verify_formula(version)?;
                super::release::stage(work, version)
            }
            Self::Standalone => super::release::stage(work, version),
        }
    }

    pub(super) fn apply(self, exe: &Path, staged: &Path, version: &str) -> Result<PathBuf, String> {
        executable(exe)?;
        match self {
            Self::Standalone => replace(exe, staged)?,
            Self::Cargo => {
                let root = parent(parent(exe)?)?;
                if !cargo_registration(root, env!("CARGO_PKG_VERSION"))? {
                    return Err("Cargo registration disappeared".into());
                }
                let work = parent(parent(parent(staged)?)?)?;
                // Cargo cannot overwrite an in-use Windows image. The independent
                // pre-activation backup is available even if Cargo fails here.
                #[cfg(windows)]
                displace(exe)?;
                cargo_install(root, &work.join("build"), version, true)?;
            }
            Self::Homebrew => {
                let prefix = brew_prefix(exe)?;
                verify_formula(version)?;
                run(brew().env("HOMEBREW_NO_AUTO_UPDATE", "1").args([
                    "upgrade",
                    "--formula",
                    FORMULA,
                ]))?;
                let current = canonical(&prefix.join("bin/troll"))?;
                if brew_prefix(&current)? != prefix
                    || canonical(&prefix.join("opt/troll/bin/troll"))? != current
                {
                    return Err(
                        "Updated Homebrew link does not identify the active Troll keg".into(),
                    );
                }
                return Ok(current);
            }
        }
        Ok(exe.to_owned())
    }

    pub(super) fn recovery_note(self, exe: &Path, original: &Path) -> String {
        if self == Self::Homebrew {
            return " Check brew info michelabboud/troll/troll before the next upgrade. The newer keg may still be installed.".into();
        }
        if self != Self::Cargo {
            return String::new();
        }
        let Some(root) = exe.parent().and_then(Path::parent) else {
            return " Check Cargo installation records.".into();
        };
        if matches!(cargo_registration(root, CURRENT), Ok(true)) {
            return String::new();
        }
        let origin = original
            .parent()
            .and_then(|dir| fs::read_to_string(dir.join(CARGO_ORIGIN)).ok())
            .unwrap_or_default();
        let source = if origin == "crates.io" {
            format!("--registry crates-io --version ={CURRENT}")
        } else {
            format!("--path <trusted-Troll-{CURRENT}-crate-directory>")
        };
        format!(
            " Cargo metadata does not confirm Troll {CURRENT}. Verify the owner with cargo install --list --root <root>. If Troll still owns this binary, repair with cargo install --locked --force --root <root> {source} --bin troll{}. Use {} for <root>.",
            if origin == "crates.io" { " troll" } else { "" },
            root.display()
        )
    }

    pub(super) fn rollback(self, exe: &Path, backup_exe: &Path) -> Result<PathBuf, String> {
        match self {
            Self::Homebrew => {
                #[cfg(unix)]
                relink_keg(&brew_prefix(exe)?, exe, backup_exe)?;
                #[cfg(not(unix))]
                return Err("Homebrew is unsupported on this platform".into());
            }
            Self::Cargo | Self::Standalone => {
                if !matches!(fs::read(exe),Ok(bytes) if bytes==fs::read(backup_exe).map_err(io_problem)?)
                {
                    replace(exe, backup_exe)?;
                }
            }
        }
        Ok(exe.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn fixture() -> (TempDir, PathBuf) {
        let home = TempDir::new();
        let dir = home.path().join("bin");
        fs::create_dir(&dir).unwrap();
        let exe = dir.join(BINARY);
        fs::write(&exe, b"original").unwrap();
        (home, canonical(&exe).unwrap())
    }

    #[test]
    fn cargo_requires_exact_owner_and_version() {
        let (home, exe) = fixture();
        let file = home.path().join(".crates2.json");
        let package = format!("troll {} (path+file:///source)", env!("CARGO_PKG_VERSION"));
        for (key, valid) in [
            (package.as_str(), true),
            ("other 1.2.3 (registry+example)", false),
            ("troll 0.0.0 (registry+example)", false),
        ] {
            fs::write(
                &file,
                serde_json::json!({"installs":{(key):{"bins":[BINARY]}}}).to_string(),
            )
            .unwrap();
            assert_eq!(detect(&exe).ok(), valid.then_some(Channel::Cargo));
            assert!(standalone(&exe).is_err());
        }
    }

    #[test]
    fn failed_cargo_receipt_repair_does_not_overwrite_unrelated_packages() {
        let (home, exe) = fixture();
        let file = home.path().join(".crates2.json");
        let record=serde_json::json!({"installs":{"other 0.1.2 (registry+example)":{"bins":["other"]},"troll 99.0.0 (registry+example)":{"bins":[BINARY]}}}).to_string();
        fs::write(&file, &record).unwrap();
        fs::write(home.path().join(CARGO_ORIGIN), "crates.io").unwrap();
        let backup = home.path().join("previous");
        fs::copy(&exe, &backup).unwrap();
        fs::write(&exe, b"new").unwrap();
        Channel::Cargo.rollback(&exe, &backup).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"original");
        assert_eq!(fs::read_to_string(file).unwrap(), record);
        let note = Channel::Cargo.recovery_note(&exe, &backup);
        assert!(note.contains(&format!("--version ={CURRENT}")));
    }

    #[test]
    fn standalone_needs_explicit_opt_in_for_custom_path_and_can_rollback() {
        let (home, exe) = fixture();
        assert!(detect(&exe).is_err());
        let channel = standalone(&exe).unwrap();
        let backup = home.path().join("previous");
        let staged = home.path().join("incoming");
        fs::copy(&exe, &backup).unwrap();
        fs::write(&staged, b"new").unwrap();
        assert_eq!(channel.apply(&exe, &staged, "1.2.3").unwrap(), exe);
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        channel.rollback(&exe, &backup).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"original");
        assert_eq!(fs::read(&backup).unwrap(), b"original");
    }

    #[cfg(unix)]
    #[test]
    fn homebrew_rollback_validates_both_links_before_switching_either() {
        use std::os::unix::fs::symlink;
        let home = TempDir::new();
        let prefix = canonical(home.path()).unwrap();
        for version in ["old", "new"] {
            let keg = prefix.join("Cellar/troll").join(version);
            fs::create_dir_all(keg.join("bin")).unwrap();
            fs::write(keg.join("bin/troll"), version).unwrap();
            fs::write(keg.join("INSTALL_RECEIPT.json"), "{}").unwrap();
        }
        let old = prefix.join("Cellar/troll/old/bin/troll");
        let new = prefix.join("Cellar/troll/new");
        let backup = prefix.join("backup");
        fs::copy(&old, &backup).unwrap();
        fs::create_dir(prefix.join("opt")).unwrap();
        fs::create_dir(prefix.join("bin")).unwrap();
        let opt = prefix.join("opt/troll");
        let bin = prefix.join("bin/troll");
        symlink(&new, &opt).unwrap();
        fs::write(&bin, "unmanaged").unwrap();
        assert!(relink_keg(&prefix, &old, &backup).is_err());
        assert_eq!(canonical(&opt).unwrap(), new);
        assert_eq!(fs::read(&bin).unwrap(), b"unmanaged");
        fs::remove_file(&bin).unwrap();
        symlink(new.join("bin/troll"), &bin).unwrap();
        relink_keg(&prefix, &old, &backup).unwrap();
        assert_eq!(canonical(&bin).unwrap(), old);
        assert_eq!(canonical(&opt.join("bin/troll")).unwrap(), old);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_or_untrusted_directory_cannot_be_forced() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let (home, exe) = fixture();
        let alias = home.path().join(BINARY);
        symlink(&exe, &alias).unwrap();
        assert!(standalone(&alias).is_err());
        fs::set_permissions(exe.parent().unwrap(), fs::Permissions::from_mode(0o777)).unwrap();
        assert!(standalone(&exe).is_err());
    }
}
