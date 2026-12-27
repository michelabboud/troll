#![cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
//! Exercise the actual upgrade CLI with a local archive and a fixture-only
//! release transport. No network, package manager, or service manager required.
mod support;
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const LATEST_URL: &str = "https://api.github.com/repos/michelabboud/troll/releases/latest";

fn newer() -> String {
    format!(
        "{}.{}.{}",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH").parse::<u64>().unwrap() + 1
    )
}

fn executable(path: &Path, contents: &str) {
    fs::write(path, contents).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

// A writer on a freshly copied Linux executable prevents execve. Limit
// retries to failed spawns so an upgrade can never run twice.
fn spawn_copy(mut spawn: impl FnMut() -> std::io::Result<Child>) -> std::io::Result<Child> {
    for delay in [5, 10, 20, 40, 80] {
        match spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                eprintln!("upgrade fixture spawn: {e}, retry in {delay} ms");
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
            result => return result,
        }
    }
    spawn()
}

#[test]
fn only_a_busy_copy_is_retried_before_launch() {
    let fixture = Fixture::new(CURRENT);
    let mut writer = Some(
        fs::OpenOptions::new()
            .write(true)
            .open(&fixture.exe)
            .unwrap(),
    );
    let mut attempts = 0;
    let mut child = spawn_copy(|| {
        attempts += 1;
        let result = Command::new(&fixture.exe)
            .arg("--version")
            .stdout(Stdio::null())
            .spawn();
        if let Some(handle) = writer.take() {
            assert_eq!(
                result.as_ref().unwrap_err().kind(),
                std::io::ErrorKind::ExecutableFileBusy
            );
            drop(handle);
        }
        result
    })
    .unwrap();
    assert!(child.wait().unwrap().success());
    assert!((2..=6).contains(&attempts));

    for (kind, expected) in [
        (std::io::ErrorKind::PermissionDenied, 1),
        (std::io::ErrorKind::ExecutableFileBusy, 6),
    ] {
        let mut calls = 0;
        let result = spawn_copy(|| {
            calls += 1;
            Err(kind.into())
        });
        assert_eq!(result.unwrap_err().kind(), kind);
        assert_eq!(calls, expected);
    }
}

struct Fixture {
    home: support::TempDir,
    exe: PathBuf,
}
impl Fixture {
    fn new(version: &str) -> Self {
        let home = support::TempDir::new();
        let root = home.path();
        fs::set_permissions(root, fs::Permissions::from_mode(0o700)).unwrap();
        for dir in [
            ".local/bin",
            "tools",
            "pkg",
            ".config/troll",
            "registry",
            "tmp",
        ] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        fs::write(
            root.join(".config/troll/config.toml"),
            "registry_home = '../../registry'\n",
        )
        .unwrap();
        fs::write(root.join("registry/registry.toml"), "schema = 3\n").unwrap();
        let exe = root.join(".local/bin/troll");
        fs::copy(env!("CARGO_BIN_EXE_troll"), &exe).unwrap();
        fs::write(
            root.join("latest"),
            json!({"tag_name":format!("v{version}"),"draft":false,"prerelease":false}).to_string(),
        )
        .unwrap();
        executable(
            &root.join("tools/curl"),
            r#"#!/bin/sh
set -eu
for url do :; done
printf '%s\n' "$url" >> "$HOME/requests"
case "$url" in
  https://api.github.com/repos/michelabboud/troll/releases/latest) cat "$HOME/latest" ;;
  https://github.com/michelabboud/troll/releases/download/v*/SHA256SUMS.txt) cat "$HOME/SHA256SUMS.txt" ;;
  https://github.com/michelabboud/troll/releases/download/v*/troll-v*-linux.tar.gz) cat "$HOME/${url##*/}" ;;
  *) exit 92 ;;
esac
"#,
        );
        Self { home, exe }
    }

    fn release(&self, bad_checksum: bool, fail_installed: bool) {
        let root = self.home.path();
        let version = newer();
        let archive = format!("troll-v{version}-{}-linux.tar.gz", std::env::consts::ARCH);
        let installed_guard = if fail_installed {
            r#"if [ "$0" = "$HOME/.local/bin/troll" ]; then
    : > "$HOME/failed-after-replacement"
    exit 64
fi"#
        } else {
            ""
        };
        executable(
            &root.join("pkg/troll"),
            &format!(
                r#"#!/bin/sh
set -eu
[ "$1" = "--version" ]
{installed_guard}
echo "troll {version}"
"#
            ),
        );
        for name in ["README.md", "LICENSE"] {
            fs::write(root.join("pkg").join(name), name).unwrap();
        }
        assert!(
            Command::new("tar")
                .current_dir(root)
                .args(["-C", "pkg", "-czf", &archive, "."])
                .status()
                .unwrap()
                .success()
        );
        let sums = Command::new("sha256sum")
            .current_dir(root)
            .arg(&archive)
            .output()
            .unwrap();
        assert!(sums.status.success());
        let mut data = sums.stdout;
        if bad_checksum {
            data[..64].fill(b'0');
        }
        fs::write(root.join("SHA256SUMS.txt"), data).unwrap();
    }
    fn run(&self, args: &[&str]) -> Output {
        let root = self.home.path();
        let mut command = Command::new(&self.exe);
        command
            .env_clear()
            .current_dir(root)
            .env("HOME", root)
            .env("TMPDIR", root.join("tmp"))
            .env("XDG_CONFIG_HOME", root.join(".config"))
            .env("XDG_STATE_HOME", root.join(".local/state"))
            .env(
                "PATH",
                std::env::join_paths([
                    root.join("tools"),
                    PathBuf::from("/usr/bin"),
                    PathBuf::from("/bin"),
                ])
                .unwrap(),
            )
            .args(["upgrade", "--json"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let out = spawn_copy(|| {
            command.spawn().inspect_err(|error| {
                if error.kind() == std::io::ErrorKind::ExecutableFileBusy {
                    // Inspect only this process and only handles to this fixture.
                    let handles: std::io::Result<Vec<_>> =
                        fs::read_dir("/proc/self/fd").map(|fds| {
                            fds.flatten()
                                .filter(|fd| {
                                    fs::read_link(fd.path()).is_ok_and(|path| path == self.exe)
                                })
                                .map(|fd| fd.file_name())
                                .collect()
                        });
                    eprintln!(
                        "busy fixture {:?}, local descriptors {handles:?}",
                        self.exe.metadata()
                    );
                }
            })
        })
        .unwrap_or_else(|error| {
            panic!("launch {:?} ({:?}): {error}", self.exe, self.exe.metadata())
        })
        .wait_with_output()
        .unwrap();
        assert_eq!(
            fs::read_to_string(root.join("registry/registry.toml")).unwrap(),
            "schema = 3\n"
        );
        out
    }
    fn success(&self, args: &[&str], status: &str) -> Value {
        let out = self.run(args);
        assert!(out.status.success(), "{out:?}");
        let result: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(result["schema"], 1);
        assert_eq!(result["channel"], "standalone");
        assert_eq!(result["status"], status);
        assert_eq!(result["current"], CURRENT);
        result
    }
    fn unchanged(&self) {
        assert_original(&self.exe);
    }
    fn only_checked(&self) {
        self.unchanged();
        assert_eq!(
            fs::read_to_string(self.home.path().join("requests"))
                .unwrap()
                .trim(),
            LATEST_URL
        );
    }
}
fn assert_original(path: &Path) {
    // Compare bytes rather than accepting a replacement claiming the old version.
    let actual = fs::read(path).unwrap();
    let expected = fs::read(env!("CARGO_BIN_EXE_troll")).unwrap();
    assert!(
        actual == expected,
        "unexpected binary at {}",
        path.display()
    );
}

#[test]
fn check_reports_available_without_downloading_or_replacing() {
    let fixture = Fixture::new(&newer());
    let result = fixture.success(&["--check"], "available");
    assert_eq!(result["latest"], newer());
    fixture.only_checked();
}
#[test]
fn equal_and_older_releases_never_replace_the_running_version() {
    for version in [CURRENT, "0.0.1"] {
        let fixture = Fixture::new(version);
        fixture.success(&["--yes"], "current");
        fixture.only_checked();
    }
}
#[test]
fn unattended_upgrade_requires_explicit_consent() {
    let fixture = Fixture::new(&newer());
    fixture.release(false, false);
    let _ = fixture.run(&[]);
    fixture.unchanged();
    if let Ok(requests) = fs::read_to_string(fixture.home.path().join("requests")) {
        assert_eq!(requests.trim(), LATEST_URL);
    }
}
#[test]
fn verified_release_replaces_binary_and_backs_up_original() {
    let fixture = Fixture::new(&newer());
    fixture.release(false, false);
    let result = fixture.success(&["--yes"], "upgraded");
    let backup = PathBuf::from(result["backup"].as_str().unwrap());
    assert!(backup.starts_with(fixture.home.path()));
    assert_original(&backup.join("troll"));
    assert_eq!(
        fs::read(&fixture.exe).unwrap(),
        fs::read(fixture.home.path().join("pkg/troll")).unwrap()
    );
}
#[test]
fn checksum_failure_leaves_original_installed() {
    let fixture = Fixture::new(&newer());
    fixture.release(true, false);
    let out = fixture.run(&["--yes"]);
    assert!(!out.status.success(), "{out:?}");
    let requests = fs::read_to_string(fixture.home.path().join("requests")).unwrap();
    assert!(requests.contains("SHA256SUMS.txt"));
    assert!(requests.contains("-linux.tar.gz"));
    fixture.unchanged();
}
#[test]
fn failure_after_publication_restores_exact_original() {
    let fixture = Fixture::new(&newer());
    fixture.release(false, true);
    let out = fixture.run(&["--yes"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(
        fixture
            .home
            .path()
            .join("failed-after-replacement")
            .is_file(),
        "{out:?}"
    );
    fixture.unchanged();
}

fn managed_success(f: &Fixture, channel: &str) {
    let out = f.run(&["--yes"]);
    assert!(out.status.success(), "{out:?}");
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["channel"], channel);
    assert_eq!(result["status"], "upgraded");
    assert_original(&Path::new(result["backup"].as_str().unwrap()).join("troll"));
}

#[test]
fn cargo_stages_then_installs_offline_into_the_original_root() {
    let f = Fixture::new(&newer());
    f.release(false, false);
    let root = f.home.path();
    let receipt = |v: &str| {
        json!({"installs":{(format!("troll {v} (registry+https://github.com/rust-lang/crates.io-index)")):{"bins":["troll"]}}}).to_string()
    };
    fs::write(root.join(".local/.crates2.json"), receipt(CURRENT)).unwrap();
    fs::write(root.join("new-receipt"), receipt(&newer())).unwrap();
    executable(
        &root.join("tools/cargo"),
        r#"#!/bin/sh
set -eu
case "$*" in
 *--offline*) [ "${10}" = "$HOME/.local" ]; test -f "$HOME/staged" ;;
 *) [ "${10}" != "$HOME/.local" ]; touch "$HOME/staged" ;;
esac
mkdir -p "${10}/bin"
cp "$HOME/pkg/troll" "${10}/bin/new"
mv "${10}/bin/new" "${10}/bin/troll"
cp "$HOME/new-receipt" "${10}/.crates2.json"
"#,
    );
    managed_success(&f, "cargo");
}

#[test]
fn brew_updates_the_linked_formula_and_backs_up_a_read_only_keg() {
    use std::os::unix::fs::symlink;
    let mut f = Fixture::new(&newer());
    f.release(false, false);
    let root = f.home.path();
    let keg = root.join("Cellar/troll").join(CURRENT);
    for dir in [root.join("opt"), root.join("bin"), keg.join("bin")] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::rename(&f.exe, keg.join("bin/troll")).unwrap();
    f.exe = keg.join("bin/troll");
    fs::set_permissions(&f.exe, fs::Permissions::from_mode(0o555)).unwrap();
    fs::write(keg.join("INSTALL_RECEIPT.json"), "{}").unwrap();
    symlink(&keg, root.join("opt/troll")).unwrap();
    symlink(&f.exe, root.join("bin/troll")).unwrap();
    fs::write(root.join("formula"),json!({"formulae":[{"full_name":"michelabboud/troll/troll","versions":{"stable":newer()}}]}).to_string()).unwrap();
    executable(
        &root.join("tools/brew"),
        r#"#!/bin/sh
set -eu
case "$1" in
 --prefix) echo "$HOME" ;;
 --cellar) echo "$HOME/Cellar" ;;
 info) cat "$HOME/formula" ;;
 fetch) touch "$HOME/fetched" ;;
 upgrade)
 test -f "$HOME/fetched"
 keg="$HOME/Cellar/troll/new"
 mkdir -p "$keg/bin"
 touch "$keg/INSTALL_RECEIPT.json"
 cp "$HOME/pkg/troll" "$keg/bin/troll"
 ln -sfn "$keg" "$HOME/opt/troll"
 ln -sfn "$keg/bin/troll" "$HOME/bin/troll" ;;
 *) exit 99 ;;
esac
"#,
    );
    managed_success(&f, "homebrew");
}
