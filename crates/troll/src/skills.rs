//! Standalone skills. No client invocation, plugin registration or registry access.
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
};

mod catalog;
use catalog::HOSTS;
use clap::{Args, Subcommand};
use serde::Serialize;

use crate::{error::CliError, output};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const FILE: &str = "SKILL.md";
// Reject large unrelated files before allocating or parsing them.
const MAX_SIZE: u64 = 1024 * 1024;

#[derive(Args)]
pub struct Skills {
    #[command(subcommand)]
    action: Action,
    /// Auto targets clients on PATH. Explicit hosts also work offline.
    #[arg(long, global = true, value_parser = catalog::targets(), default_value = "auto")]
    host: String,
    /// Absolute skills folder for one named host. Appends troll/SKILL.md.
    #[arg(long, global = true)]
    skills_dir: Option<PathBuf>,
}

#[derive(Subcommand, Clone, Copy, PartialEq)]
enum Action {
    /// List supported clients and manual export targets
    List,
    /// Inspect the installed skills without writing anything
    Status,
    /// Install missing skills without replacing existing files
    Install,
    /// Refresh older, unchanged skills managed by troll
    Upgrade,
}

#[derive(Serialize)]
struct Report {
    schema: u32,
    version: &'static str,
    hosts: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    host: &'static str,
    detected: bool,
    path: Option<String>,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

// Windows verbatim paths can collapse parent components during PathBuf::push.
// Validate raw user input before appending even a fixed directory name.
fn valid_root(path: &Path) -> bool {
    path.is_absolute() && !path.components().any(|c| c == Component::ParentDir)
}

pub fn run(args: Skills, json: bool) -> Result<i32, CliError> {
    let multiple = matches!(args.host.as_str(), "auto" | "all");
    if args.skills_dir.is_some() && (multiple || args.action == Action::List) {
        return Err(CliError::Usage(clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--skills-dir requires one named --host and status, install or upgrade",
        )));
    }
    let clients = HOSTS.iter().filter(|h| multiple || h.matches(&args.host));
    if args.action == Action::List {
        let entries = clients.collect::<Vec<_>>();
        let report =
            serde_json::json!({"schema": output::SCHEMA, "version": VERSION, "hosts": entries});
        output::write(json, &report, |out| {
            for h in entries {
                let location = h.root.map_or_else(
                    || "export only, supply --skills-dir".to_owned(),
                    |root| format!("~/{root}/skills"),
                );
                writeln!(out, "{:14} {:22} {location}", h.host, h.name)?;
            }
            Ok(())
        })?;
        return Ok(0);
    }
    let mut hosts = Vec::new();
    let mut selected = false;
    let mut failed = false;
    let mut shared_result = None;
    for client in clients {
        if multiple && client.root.is_none() {
            continue;
        }
        let host = client.host;
        let detected = client.launchers.iter().any(|name| on_path(name));
        let dir = args
            .skills_dir
            .clone()
            .or_else(|| client.directory())
            .filter(|p| valid_root(p))
            .map(|p| p.join("troll"));
        let mut row = Row {
            host,
            detected,
            path: dir.as_ref().map(|p| p.join(FILE).display().to_string()),
            status: "not_detected",
            detail: None,
        };
        if args.action == Action::Status || args.host != "auto" || detected {
            selected = true;
            let marker = client.marker();
            let apply = || {
                let body = if marker == "claude" {
                    include_str!("../embedded/integrations/claude-code/skills/troll/SKILL.md")
                } else {
                    include_str!("../embedded/integrations/codex/skills/troll/SKILL.md")
                };
                match dir {
                    Some(dir) => manage(&dir, args.action, marker, body).map_err(|e| e.to_string()),
                    None if client.root.is_none() => {
                        Err("export requires an absolute --skills-dir without '..'".to_owned())
                    }
                    None => Err(
                        "expected an absolute user home or skills directory without '..'"
                            .to_owned(),
                    ),
                }
            };
            let result = if marker == "codex" {
                shared_result.get_or_insert_with(apply).clone()
            } else {
                apply()
            };
            match result {
                Ok(status) => row.status = status,
                Err(error) => {
                    failed = true;
                    row.status = "error";
                    row.detail = Some(error);
                }
            }
        }
        hosts.push(row);
    }
    let report = Report {
        schema: output::SCHEMA,
        version: VERSION,
        hosts,
    };
    output::write(json, &report, |out| {
        for row in &report.hosts {
            let detection = if row.detected {
                "on PATH"
            } else {
                "not on PATH"
            };
            write!(
                out,
                "{} ({detection})  {}  {:?}",
                row.host,
                row.status,
                row.path.as_deref().unwrap_or("unknown path")
            )?;
            if let Some(detail) = &row.detail {
                write!(out, "  {detail}")?;
            }
            writeln!(out)?;
        }
        if !selected {
            writeln!(
                out,
                "No clients detected. Run troll skills list and select --host explicitly."
            )?;
        }
        Ok(())
    })?;
    Ok(i32::from(failed || !selected))
}

fn on_path(host: &str) -> bool {
    #[cfg(windows)]
    let suffixes = [".exe", ".cmd", ".bat", ".com"];
    #[cfg(not(windows))]
    let suffixes = [""];
    env::var_os("PATH").is_some_and(|path| {
        env::split_paths(&path)
            .filter(|p| p.is_absolute())
            .any(|dir| {
                suffixes.iter().any(|suffix| {
                    let Ok(meta) = fs::metadata(dir.join(format!("{host}{suffix}"))) else {
                        return false;
                    };
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        if meta.permissions().mode() & 0o111 == 0 {
                            return false;
                        }
                    }
                    meta.is_file()
                })
            })
    })
}

// A stable FNV-1a checksum identifies accidental edits. This is not a signature.
// Keep the marker in the file so a publish cannot separate it from its contents.
fn managed(host: &str, version: &str, body: &str) -> String {
    let prefix = format!("{body}\n<!-- troll-skill-v1 {host} {version} ");
    let checksum = prefix.bytes().fold(0xcbf29ce484222325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    format!("{prefix}{checksum:016x} -->\n")
}

fn older(contents: &str, host: &str) -> bool {
    let Some((body, tail)) = contents.rsplit_once(&format!("\n<!-- troll-skill-v1 {host} ")) else {
        return false;
    };
    let Some((version, _)) = tail.split_once(' ') else {
        return false;
    };
    fn numbers(s: &str) -> Option<[u64; 3]> {
        let mut parts = s.split('.');
        let result = [
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
        ];
        (parts.next().is_none()).then_some(result)
    }
    matches!((numbers(version), numbers(VERSION)), (Some(old), Some(current)) if old < current)
        && managed(host, version, body) == contents
}

fn manage(dir: &Path, action: Action, host: &str, body: &str) -> io::Result<&'static str> {
    let missing = || match action {
        Action::Upgrade => Err(io::Error::other(
            "no installed skill, run troll skills install",
        )),
        _ => Ok("missing"),
    };
    let Some(folder) = destination::Folder::open(dir, action == Action::Install)? else {
        return missing();
    };
    let expected = managed(host, VERSION, body);
    let previous = folder.read(FILE)?;
    let status = match previous.as_deref() {
        None if action == Action::Install => "installed",
        None => return missing(),
        Some(text) if text == expected => return Ok("current"),
        Some(text) if older(text, host) => match action {
            Action::List | Action::Status => return Ok("outdated"),
            Action::Install => {
                return Err(io::Error::other(
                    "older skill installed, run troll skills upgrade",
                ));
            }
            Action::Upgrade => "upgraded",
        },
        Some(_) => {
            return Err(io::Error::other(
                "edited, unmanaged or newer skill, inspect it before retrying",
            ));
        }
    };
    let nonce = getrandom::u64().map_err(|e| io::Error::other(e.to_string()))?;
    let stage = format!(".troll-{nonce:016x}");
    let mut file = folder.create(&stage)?;
    file.write_all(expected.as_bytes())?;
    file.sync_all()?;
    drop(file);
    if folder.read(FILE)? != previous {
        return Err(io::Error::other(format!(
            "skill changed during install, staged copy retained at {stage}"
        )));
    }
    folder.publish(&stage, previous.as_deref())?;
    Ok(status)
}

fn read_file(file: fs::File) -> io::Result<String> {
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > MAX_SIZE {
        return Err(io::Error::other(
            "expected a regular skill file up to 1 MiB",
        ));
    }
    let mut text = String::new();
    file.take(MAX_SIZE + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_SIZE {
        return Err(io::Error::other("skill exceeds 1 MiB"));
    }
    Ok(text)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod destination {
    use super::*;
    use rustix::fs::{Mode, OFlags, RenameFlags, mkdirat, openat, renameat_with};
    use std::os::unix::fs::MetadataExt;

    pub(super) struct Folder(fs::File);

    impl Folder {
        pub(super) fn open(path: &Path, create: bool) -> io::Result<Option<Self>> {
            // Resolve one component per descriptor. A renamed parent cannot redirect a write.
            let mut dir = fs::File::open("/")?;
            for part in path.components() {
                let Component::Normal(name) = part else {
                    continue;
                };
                let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
                let open = || openat(&dir, name, flags, Mode::empty());
                dir = match open() {
                    Ok(fd) => fd.into(),
                    Err(rustix::io::Errno::NOENT) if !create => return Ok(None),
                    Err(rustix::io::Errno::NOENT) => {
                        match mkdirat(&dir, name, Mode::RWXU) {
                            Ok(()) | Err(rustix::io::Errno::EXIST) => (),
                            Err(e) => return Err(e.into()),
                        }
                        open()?.into()
                    }
                    Err(e) => return Err(e.into()),
                };
            }
            if dir.metadata()?.uid() != rustix::process::geteuid().as_raw() {
                return Err(io::Error::other("skill directory belongs to another user"));
            }
            dir.try_lock().map_err(io::Error::other)?;
            Ok(Some(Self(dir)))
        }

        pub(super) fn read(&self, name: &str) -> io::Result<Option<String>> {
            let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
            let file = match openat(&self.0, name, flags, Mode::empty()) {
                Ok(fd) => fs::File::from(fd),
                Err(rustix::io::Errno::NOENT) => return Ok(None),
                Err(e) => return Err(e.into()),
            };
            let meta = file.metadata()?;
            if meta.uid() != rustix::process::geteuid().as_raw() || meta.nlink() != 1 {
                return Err(io::Error::other(
                    "expected a singly linked file owned by this user",
                ));
            }
            read_file(file).map(Some)
        }

        pub(super) fn create(&self, name: &str) -> io::Result<fs::File> {
            let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC;
            Ok(openat(&self.0, name, flags, Mode::RUSR | Mode::WUSR)?.into())
        }

        pub(super) fn publish(&self, stage: &str, previous: Option<&str>) -> io::Result<()> {
            let flags = if previous.is_some() {
                RenameFlags::EXCHANGE
            } else {
                RenameFlags::NOREPLACE
            };
            renameat_with(&self.0, stage, &self.0, FILE, flags)?;
            // Keep the displaced inode under the stage name for late editor writes.
            if previous.is_some()
                && !matches!(self.read(stage), Ok(text) if text.as_deref() == previous)
            {
                return Err(io::Error::other(format!(
                    "skill changed during upgrade, displaced file retained at {stage}"
                )));
            }
            Ok(())
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod destination {
    use super::*;
    #[cfg(windows)]
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};

    pub(super) struct Folder {
        path: PathBuf,
        // Deny rename/delete while these components are in use.
        #[cfg(windows)]
        _handles: Vec<fs::File>,
    }

    #[cfg(windows)]
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    #[cfg(windows)]
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    #[cfg(windows)]
    const SHARE_READ_WRITE: u32 = 3;

    fn check(meta: &fs::Metadata) -> io::Result<()> {
        #[cfg(windows)]
        if meta.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other("refusing a Windows reparse point"));
        }
        if meta.is_symlink() {
            return Err(io::Error::other("refusing a symbolic link"));
        }
        Ok(())
    }

    impl Folder {
        pub(super) fn open(path: &Path, create: bool) -> io::Result<Option<Self>> {
            #[cfg(windows)]
            let mut handles = Vec::new();
            let mut current = PathBuf::new();
            for part in path.components() {
                current.push(part);
                if !matches!(part, Component::Normal(_)) {
                    continue;
                }
                match fs::symlink_metadata(&current) {
                    Ok(meta) => check(&meta)?,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {
                        if !create {
                            return Ok(None);
                        }
                        fs::create_dir(&current)?;
                    }
                    Err(e) => return Err(e),
                }
                #[cfg(windows)]
                {
                    let file = fs::OpenOptions::new()
                        .access_mode(0)
                        .share_mode(SHARE_READ_WRITE)
                        .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS)
                        .open(&current)?;
                    check(&file.metadata()?)?;
                    handles.push(file);
                }
                if !fs::symlink_metadata(&current)?.is_dir() {
                    return Err(io::Error::other("expected a skill directory"));
                }
            }
            Ok(Some(Self {
                path: current,
                #[cfg(windows)]
                _handles: handles,
            }))
        }

        pub(super) fn read(&self, name: &str) -> io::Result<Option<String>> {
            let path = self.path.join(name);
            match fs::symlink_metadata(&path) {
                Ok(meta) => check(&meta)?,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(e),
            }
            let mut opts = fs::OpenOptions::new();
            #[cfg(windows)]
            opts.custom_flags(OPEN_REPARSE_POINT);
            let file = opts.read(true).open(path)?;
            check(&file.metadata()?)?;
            read_file(file).map(Some)
        }

        pub(super) fn create(&self, name: &str) -> io::Result<fs::File> {
            fs::File::create_new(self.path.join(name))
        }

        pub(super) fn publish(&self, stage: &str, previous: Option<&str>) -> io::Result<()> {
            let file = self.path.join(FILE);
            let staged = self.path.join(stage);
            let backup = format!("{stage}.previous");
            if previous.is_some() {
                fs::rename(&file, self.path.join(&backup))?;
                if !matches!(self.read(&backup), Ok(text) if text.as_deref() == previous) {
                    return Err(io::Error::other(format!(
                        "skill changed during upgrade, displaced file retained at {backup}"
                    )));
                }
            }
            if let Err(e) = fs::hard_link(&staged, file) {
                return Err(if previous.is_some() {
                    io::Error::other(format!("{e}, previous skill retained at {backup}"))
                } else {
                    e
                });
            }
            fs::remove_file(staged)?;
            // Keep the backup even after success for late editor writes.
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn late_editor_write_survives_skill_upgrade() {
        let home = TempDir::new();
        let root = home.path().canonicalize().unwrap();
        let path = root.join(FILE);
        let old = managed("codex", "0.0.1", "previous content");
        fs::write(&path, &old).unwrap();
        let mut editor = fs::OpenOptions::new().append(true).open(&path).unwrap();
        manage(&root, Action::Upgrade, "codex", "current content").unwrap();
        editor.write_all(b"late change").unwrap();
        drop(editor);
        assert!(fs::read_dir(&root).unwrap().flatten().any(|entry| {
            entry.path() != path
                && fs::read_to_string(entry.path()).unwrap() == format!("{old}late change")
        }));
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            managed("codex", VERSION, "current content")
        );
    }

    #[test]
    fn only_upgrade_older_intact_host_specific_skills() {
        let home = TempDir::new();
        let root = home.path().canonicalize().unwrap();
        let path = root.join(FILE);
        let old = managed("codex", "0.0.1", "previous content");
        fs::write(&path, &old).unwrap();
        let apply = |action, host| manage(&root, action, host, "current content");
        assert_eq!(apply(Action::Status, "codex").unwrap(), "outdated");
        assert!(apply(Action::Install, "codex").is_err());
        assert!(apply(Action::Upgrade, "claude").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), old);
        let edited = old.replace("previous", "personal");
        fs::write(&path, &edited).unwrap();
        assert!(apply(Action::Upgrade, "codex").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), edited);
        fs::write(&path, old).unwrap();
        assert_eq!(apply(Action::Upgrade, "codex").unwrap(), "upgraded");
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .starts_with("current content")
        );
        assert_eq!(apply(Action::Upgrade, "codex").unwrap(), "current");
        let newer = managed("codex", "999.0.0", "future");
        fs::write(&path, &newer).unwrap();
        assert!(apply(Action::Upgrade, "codex").is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), newer);
    }
}
