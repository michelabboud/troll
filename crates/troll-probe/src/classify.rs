use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::{Listener, Owner};

const DEFAULT_PROJECT_ROOT: &str = "projects";
// Match Git's gitfile size limit when inspecting another process's directory.
const MAX_GITFILE_BYTES: u64 = 1024 * 1024;
const DEFAULT_THIRD_PARTY: &[&str] = &[
    "docker-proxy",
    "com.docker.*",
    "wslrelay",
    "qemu-system-*",
    "adb",
];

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
            .map(|home| PathBuf::from(home).join(DEFAULT_PROJECT_ROOT))
            .into_iter()
            .collect();
        Self {
            project_roots,
            third_party: DEFAULT_THIRD_PARTY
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

/// Resolve a `.git` directory or worktree `.git` file to its gitdir path.
fn git_repo_dir(path: &Path) -> Option<PathBuf> {
    let marker = path.join(".git");
    let metadata = fs::metadata(&marker).ok()?;
    if metadata.is_dir() {
        return fs::symlink_metadata(marker.join("HEAD"))
            .is_ok_and(|head| head.is_file() || head.is_symlink())
            .then_some(marker);
    }
    if !metadata.is_file() || metadata.len() > MAX_GITFILE_BYTES {
        return None;
    }
    let mut gitfile = Vec::new();
    if fs::File::open(marker)
        .and_then(|file| file.take(MAX_GITFILE_BYTES + 1).read_to_end(&mut gitfile))
        .is_err()
        || gitfile.len() as u64 > MAX_GITFILE_BYTES
    {
        return None;
    }
    let target = gitfile.strip_prefix(b"gitdir:").map(<[u8]>::trim_ascii)?;
    if target.is_empty() {
        return None;
    }
    #[cfg(unix)]
    let target = {
        use std::os::unix::ffi::OsStrExt;

        OsStr::from_bytes(target)
    };
    #[cfg(not(unix))]
    let target = std::str::from_utf8(target).ok()?;
    let resolved = path.join(target);
    resolved.is_dir().then_some(resolved)
}

/// If `candidate` is a linked Git worktree (`.git` file pointing at
/// `<main-repo>/.git/worktrees/<lane>`), return `<main-repo>`'s folder name.
fn worktree_main_repo_name(candidate: &Path) -> Option<std::ffi::OsString> {
    let marker = candidate.join(".git");
    if !fs::metadata(&marker).ok()?.is_file() {
        return None;
    }
    let gitdir = git_repo_dir(candidate)?;
    let commondir_file = gitdir.join("commondir");
    if let Ok(text) = fs::read_to_string(&commondir_file) {
        let rel = text.trim();
        if !rel.is_empty() {
            let common = gitdir.join(rel).canonicalize().ok()?;
            if common.file_name() == Some(OsStr::new(".git")) {
                return common.parent()?.file_name().map(OsStr::to_os_string);
            }
        }
    }
    let parent = gitdir.parent()?;
    if parent.file_name() == Some(OsStr::new("worktrees")) {
        let common_git = parent.parent()?;
        if common_git.file_name() == Some(OsStr::new(".git")) {
            return common_git.parent()?.file_name().map(OsStr::to_os_string);
        }
    }
    None
}

fn project_under(path: &Path, root: &Path) -> Option<std::ffi::OsString> {
    let relative = path.strip_prefix(root).ok()?;
    let first_component = relative.components().next()?.as_os_str();
    // The configured root groups projects, so the Git search ends below it.
    path.ancestors()
        .take_while(|candidate| *candidate != root)
        .find(|candidate| is_git_top_level(candidate))
        .and_then(|candidate| {
            worktree_main_repo_name(candidate)
                .or_else(|| candidate.file_name().map(OsStr::to_os_string))
        })
        .or_else(|| Some(first_component.to_os_string()))
}

fn matches_pattern(name: &OsStr, pattern: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix('*') {
        !prefix.contains('*') && name.as_encoded_bytes().starts_with(prefix.as_bytes())
    } else {
        !pattern.contains('*') && name == pattern
    }
}
