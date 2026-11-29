use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{Listener, Owner};

const DEFAULT_PROJECT_ROOT: &str = "projects";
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

    fn project_folder<'a>(&self, owner: &'a Owner) -> Option<&'a OsStr> {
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

fn project_under<'a>(path: &'a Path, root: &Path) -> Option<&'a OsStr> {
    let relative = path.strip_prefix(root).ok()?;
    let first_component = relative.components().next()?.as_os_str();
    // The configured root groups projects, so the Git search ends below it.
    path.ancestors()
        .take_while(|candidate| *candidate != root)
        .find(|candidate| {
            fs::symlink_metadata(candidate.join(".git"))
                .is_ok_and(|metadata| metadata.is_file() || metadata.is_dir())
        })
        .and_then(Path::file_name)
        .or(Some(first_component))
}

fn matches_pattern(name: &OsStr, pattern: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix('*') {
        !prefix.contains('*') && name.as_encoded_bytes().starts_with(prefix.as_bytes())
    } else {
        !pattern.contains('*') && name == pattern
    }
}
