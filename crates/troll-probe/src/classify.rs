use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::{Listener, Owner};

const DEFAULT_PROJECT_ROOT: &str = "projects";
// Match Git's gitfile size limit when inspecting another process's directory.
const MAX_GITFILE_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Ours,
    System,
    ThirdParty,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Classification {
    pub kind: Kind,
    pub project: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClassifierConfig {
    pub project_roots: Vec<PathBuf>,
    pub third_party: Vec<String>,
    pub current_uid: u32,
}

impl ClassifierConfig {
    /// Use the default project root and third-party names for this user's UID.
    pub fn new(current_uid: u32) -> Self {
        let project_roots = std::env::var_os("HOME")
            .filter(|home| !home.is_empty())
            .or_else(|| std::env::var_os("USERPROFILE").filter(|home| !home.is_empty()))
            .map(|home| PathBuf::from(home).join(DEFAULT_PROJECT_ROOT))
            .into_iter()
            .collect();
        Self {
            project_roots,
            third_party: crate::default_third_party()
                .iter()
                .map(|&name| name.to_owned())
                .collect(),
            current_uid,
        }
    }

    /// Classify the lowest-PID owner for display. Both working directory and
    /// executable can identify a project; the working directory takes priority.
    pub fn classify(&self, listener: &Listener) -> Classification {
        let mut project = None;
        let kind = if let Some(owner) = listener.owners.iter().min_by_key(|owner| owner.pid) {
            if let Some(folder) = self.project_folder(owner) {
                project = folder.to_str().map(str::to_owned);
                Kind::Ours
            } else if self.matches_third_party(owner) {
                Kind::ThirdParty
            } else if owner.uid.is_some_and(|uid| uid != self.current_uid) {
                Kind::System
            } else {
                Kind::Unknown
            }
        } else {
            Kind::System
        };
        Classification { kind, project }
    }

    fn project_folder(&self, owner: &Owner) -> Option<std::ffi::OsString> {
        [owner.cwd.as_deref(), owner.exe.as_deref()]
            .into_iter()
            .flatten()
            .find_map(|path| {
                self.project_roots
                    .iter()
                    .find_map(|root| project_under(path, root))
            })
    }

    fn matches_third_party(&self, owner: &Owner) -> bool {
        let name = match owner.exe.as_deref() {
            Some(exe) => exe.file_name(),
            None => owner.name.as_deref().map(OsStr::new),
        };
        name.is_some_and(|name| {
            self.third_party
                .iter()
                .any(|pattern| matches_pattern(name, pattern))
        })
    }
}

/// Whether a directory has a Git repository or worktree marker.
pub fn is_git_top_level(path: &Path) -> bool {
    git_repo_dir(path).is_some()
}

// Read only small, regular control files. Never invoke git or load repository config.
fn control_file(path: &Path) -> Option<Vec<u8>> {
    let metadata = fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_GITFILE_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_GITFILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_GITFILE_BYTES {
        return None;
    }
    while matches!(bytes.last(), Some(b'\r' | b'\n')) {
        bytes.pop();
    }
    Some(bytes)
}

fn resolve_control_path(base: &Path, value: &[u8]) -> Option<PathBuf> {
    if value.is_empty() || value.contains(&0) {
        return None;
    }
    #[cfg(unix)]
    let target = {
        use std::os::unix::ffi::OsStrExt;
        OsStr::from_bytes(value)
    };
    #[cfg(not(unix))]
    let target = std::str::from_utf8(value).ok()?;
    Some(base.join(target))
}

// Keep the common directory for a linked worktree. A separate gitdir
// without a commondir still takes its project name from the working tree.
fn git_repo_dir(path: &Path) -> Option<PathBuf> {
    let marker = path.join(".git");
    let gitdir = if marker.is_dir() {
        marker
    } else {
        resolve_control_path(path, control_file(&marker)?.strip_prefix(b"gitdir: ")?)?
    };
    let head = gitdir.join("HEAD");
    if fs::symlink_metadata(&head).ok()?.is_symlink() {
        if !fs::read_link(head).ok()?.starts_with("refs") {
            return None;
        }
    } else {
        let text = control_file(&head)?;
        let symbolic = text
            .strip_prefix(b"ref:")
            .is_some_and(|name| name.trim_ascii_start().starts_with(b"refs/"));
        let detached = matches!(text.len(), 40 | 64) && text.iter().all(u8::is_ascii_hexdigit);
        if !symbolic && !detached {
            return None;
        }
    }
    let reference = gitdir.join("commondir");
    let common = match fs::symlink_metadata(&reference) {
        Ok(_) => resolve_control_path(&gitdir, &control_file(&reference)?)?
            .canonicalize()
            .ok()?,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return (gitdir.join("objects").is_dir() && gitdir.join("refs").is_dir())
                .then(|| path.to_owned());
        }
        Err(_) => return None,
    };
    if !common.join("objects").is_dir() || !common.join("refs").is_dir() {
        return None;
    }
    if common.file_name() == Some(OsStr::new(".git")) {
        return Some(common.parent()?.to_owned());
    }
    Some(path.to_owned())
}

fn project_under(path: &Path, root: &Path) -> Option<std::ffi::OsString> {
    let relative = path.strip_prefix(root).ok()?;
    let first_component = relative.components().next()?.as_os_str();
    // The configured root groups projects, so the Git search ends below it.
    path.ancestors()
        .take_while(|candidate| *candidate != root)
        .find_map(git_repo_dir)
        .and_then(|project| project.file_name().map(OsStr::to_os_string))
        .or_else(|| Some(first_component.to_os_string()))
}

fn matches_pattern(name: &OsStr, pattern: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix('*') {
        !prefix.contains('*') && name.as_encoded_bytes().starts_with(prefix.as_bytes())
    } else {
        !pattern.contains('*') && name == pattern
    }
}
