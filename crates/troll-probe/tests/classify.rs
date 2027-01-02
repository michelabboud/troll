use std::fs;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::Command;

use troll_probe::{Classification, ClassifierConfig, Kind, Listener, Owner, is_git_top_level};

mod support;
use support::Fixture;

const CURRENT_UID: u32 = 1000;
const OTHER_UID: u32 = 1001;

fn config(roots: Vec<PathBuf>) -> ClassifierConfig {
    ClassifierConfig {
        project_roots: roots,
        ..ClassifierConfig::new(CURRENT_UID)
    }
}

fn owner() -> Owner {
    Owner {
        pid: 10,
        name: None,
        exe: None,
        cwd: None,
        uid: Some(CURRENT_UID),
    }
}

fn listener(owners: Vec<Owner>) -> Listener {
    Listener {
        addr: Ipv4Addr::LOCALHOST.into(),
        port: 8080,
        protocol: troll_core::Protocol::Tcp,
        inode: 123,
        uid: CURRENT_UID,
        owners,
        container: None,
    }
}

fn expected(kind: Kind, project: Option<&str>) -> Classification {
    Classification {
        kind,
        project: project.map(str::to_owned),
    }
}

fn project_root(fixture: &Fixture) -> PathBuf {
    let root = fixture.path().join("projects");
    fs::create_dir(&root).unwrap();
    root
}

fn git_directory(path: &Path) {
    fs::create_dir_all(path.join("objects")).unwrap();
    fs::create_dir_all(path.join("refs")).unwrap();
    fs::write(path.join("HEAD"), "ref: refs/heads/main\n").unwrap();
}

#[test]
fn uses_git_directory_nearest_to_working_directory() {
    let fixture = Fixture::new();
    let root = project_root(&fixture);
    git_directory(&root.join("group/.git"));
    git_directory(&root.join("group/app/.git"));
    let cwd = root.join("group/app/src/server");
    fs::create_dir_all(&cwd).unwrap();
    let socket = listener(vec![Owner {
        cwd: Some(cwd),
        exe: Some("/usr/bin/docker-proxy".into()),
        uid: Some(OTHER_UID),
        ..owner()
    }]);

    assert_eq!(
        config(vec![root]).classify(&socket),
        expected(Kind::Ours, Some("app"))
    );
}

#[test]
fn uses_git_file_from_executable_path() {
    let fixture = Fixture::new();
    let root = project_root(&fixture);
    let worktree = root.join("group/worktree");
    fs::create_dir_all(worktree.join("target/debug")).unwrap();
    let main = root.join("group/main/.git");
    git_directory(&main);
    let lane = main.join("worktrees/one");
    fs::create_dir_all(&lane).unwrap();
    fs::write(lane.join("commondir"), "../..\n").unwrap();
    fs::write(lane.join("HEAD"), "ref: refs/heads/one\n").unwrap();
    fs::write(
        worktree.join(".git"),
        "gitdir: ../main/.git/worktrees/one\n",
    )
    .unwrap();
    let socket = listener(vec![Owner {
        cwd: Some("/tmp".into()),
        exe: Some(worktree.join("target/debug/binary")),
        ..owner()
    }]);

    // Linked Git worktrees resolve to the main repository name (`main`).
    assert_eq!(
        config(vec![root.clone()]).classify(&socket),
        expected(Kind::Ours, Some("main"))
    );

    // Non-worktree `.git` files (e.g. separate gitdir) keep the folder's own name.
    let detached = root.join("group/detached");
    fs::create_dir_all(detached.join("target/debug")).unwrap();
    git_directory(&root.join("group/separate-gitdir"));
    fs::write(detached.join(".git"), "gitdir: ../separate-gitdir\n").unwrap();
    let detached_socket = listener(vec![Owner {
        cwd: Some("/tmp".into()),
        exe: Some(detached.join("target/debug/binary")),
        ..owner()
    }]);
    assert_eq!(
        config(vec![root]).classify(&detached_socket),
        expected(Kind::Ours, Some("detached"))
    );
}

#[test]
fn falls_back_to_first_component_below_project_root() {
    let fixture = Fixture::new();
    let root = project_root(&fixture);
    fs::create_dir(root.join(".git")).unwrap();
    let cwd = root.join("scratch/nested/app");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir(root.join("scratch/nested/.git")).unwrap();
    let socket = listener(vec![Owner {
        cwd: Some(cwd),
        ..owner()
    }]);

    assert_eq!(
        config(vec![root]).classify(&socket),
        expected(Kind::Ours, Some("scratch"))
    );
}

#[test]
fn git_top_level_requires_valid_head_objects_and_refs() {
    let fixture = Fixture::new();
    let empty = fixture.path().join("empty");
    let directory = fixture.path().join("directory");
    let worktree = fixture.path().join("worktree");
    let invalid = fixture.path().join("invalid");
    let dangling = fixture.path().join("dangling");
    for path in [&empty, &directory, &worktree, &invalid, &dangling] {
        fs::create_dir(path).unwrap();
    }
    fs::create_dir(empty.join(".git")).unwrap();
    let repo = directory.join(".git");
    fs::create_dir(&repo).unwrap();
    fs::write(repo.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    assert!(!is_git_top_level(&directory));
    fs::create_dir(repo.join("objects")).unwrap();
    assert!(!is_git_top_level(&directory));
    fs::create_dir(repo.join("refs")).unwrap();
    git_directory(&worktree.join("elsewhere"));
    fs::write(worktree.join(".git"), "gitdir: elsewhere\r\n").unwrap();
    fs::write(invalid.join(".git"), "not a gitdir\n").unwrap();
    fs::write(dangling.join(".git"), "gitdir: elsewhere\n").unwrap();
    assert!(!is_git_top_level(&empty));
    assert!(is_git_top_level(&directory));
    assert!(is_git_top_level(&worktree));
    assert!(!is_git_top_level(&invalid));
    assert!(!is_git_top_level(&dangling));
}

#[cfg(unix)]
#[test]
fn dangling_head_symlink_marks_a_git_top_level() {
    let fixture = Fixture::new();
    let git_dir = fixture.path().join(".git");
    fs::create_dir_all(git_dir.join("objects")).unwrap();
    fs::create_dir_all(git_dir.join("refs")).unwrap();
    let head = git_dir.join("HEAD");
    std::os::unix::fs::symlink("refs/heads/unborn", &head).unwrap();

    assert!(!head.exists());
    assert!(is_git_top_level(fixture.path()));
}

#[test]
fn working_directory_wins_when_project_paths_disagree() {
    let fixture = Fixture::new();
    let root = project_root(&fixture);
    let socket = listener(vec![Owner {
        cwd: Some(root.join("working")),
        exe: Some(root.join("built/bin")),
        ..owner()
    }]);

    assert_eq!(
        config(vec![root]).classify(&socket),
        expected(Kind::Ours, Some("working"))
    );
}

#[test]
fn paths_with_shared_text_prefix_are_outside_project_root() {
    let fixture = Fixture::new();
    let root = project_root(&fixture);
    let socket = listener(vec![Owner {
        cwd: Some(root.with_file_name("projects2").join("app")),
        ..owner()
    }]);

    assert_eq!(
        config(vec![root]).classify(&socket),
        expected(Kind::Unknown, None)
    );
}

#[test]
fn chooses_lowest_pid_when_owners_have_different_projects() {
    let fixture = Fixture::new();
    let root = project_root(&fixture);
    let socket = listener(vec![
        Owner {
            pid: 100,
            cwd: Some(root.join("later/src")),
            ..owner()
        },
        Owner {
            pid: 12,
            cwd: Some(root.join("earlier/src")),
            ..owner()
        },
    ]);

    assert_eq!(
        config(vec![root]).classify(&socket),
        expected(Kind::Ours, Some("earlier"))
    );
}

#[test]
fn matches_executable_prefix_before_owner_uid() {
    let socket = listener(vec![Owner {
        exe: Some("/opt/docker/com.docker.backend".into()),
        uid: Some(OTHER_UID),
        ..owner()
    }]);

    assert_eq!(
        config(vec![]).classify(&socket),
        expected(Kind::ThirdParty, None)
    );
}

#[test]
fn exact_pattern_does_not_match_a_longer_executable_name() {
    let config = config(vec![]);
    let classify = |exe| {
        config.classify(&listener(vec![Owner {
            exe: Some(Path::new("/usr/bin").join(exe)),
            ..owner()
        }]))
    };

    assert_eq!(classify("docker-proxy"), expected(Kind::ThirdParty, None));
    assert_eq!(
        classify("docker-proxy-other"),
        expected(Kind::Unknown, None)
    );
}

#[test]
fn executable_overrides_a_matching_comm_for_another_user() {
    let socket = listener(vec![Owner {
        name: Some("docker-proxy".into()),
        exe: Some("/usr/bin/sleep".into()),
        uid: Some(OTHER_UID),
        ..owner()
    }]);

    assert_eq!(
        config(vec![]).classify(&socket),
        expected(Kind::System, None)
    );
}

#[test]
fn falls_back_to_comm_when_executable_could_not_be_read() {
    let socket = listener(vec![Owner {
        name: Some("docker-proxy".into()),
        uid: Some(OTHER_UID),
        ..owner()
    }]);

    assert_eq!(
        config(vec![]).classify(&socket),
        expected(Kind::ThirdParty, None)
    );
}

#[test]
fn system_when_there_is_no_visible_owner() {
    assert_eq!(
        config(vec![]).classify(&listener(vec![])),
        expected(Kind::System, None)
    );
}

#[test]
fn unknown_when_visible_owner_uid_is_unavailable() {
    let socket = listener(vec![Owner {
        uid: None,
        ..owner()
    }]);

    assert_eq!(
        config(vec![]).classify(&socket),
        expected(Kind::Unknown, None)
    );
}

#[test]
fn defaults_use_home_and_documented_third_party_names() {
    let config = ClassifierConfig::new(CURRENT_UID);
    if let Some(home) = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|home| !home.is_empty())
    {
        assert_eq!(config.project_roots, [PathBuf::from(home).join("projects")]);
    } else {
        assert!(config.project_roots.is_empty());
    }
    #[cfg(target_os = "macos")]
    let expected_third_party: &[&str] = &[
        "docker-proxy",
        "com.docker.*",
        "mDNSResponder",
        "rapportd",
        "ControlCenter",
        "AirPlayXPCHelper",
        "qemu-system-*",
        "adb",
    ];
    #[cfg(target_os = "windows")]
    let expected_third_party: &[&str] = &[
        "docker-proxy",
        "com.docker.*",
        "wslrelay.exe",
        "wslrelay",
        "vpnkit.exe",
        "qemu-system-*",
        "adb.exe",
        "adb",
        "System",
        "svchost.exe",
    ];
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let expected_third_party: &[&str] = &[
        "docker-proxy",
        "com.docker.*",
        "wslrelay",
        "qemu-system-*",
        "adb",
    ];
    assert_eq!(config.third_party, expected_third_party);
    assert_eq!(config.current_uid, CURRENT_UID);
}

#[test]
fn no_default_project_root_when_home_is_unset() {
    if std::env::var_os("HOME").is_none() && std::env::var_os("USERPROFILE").is_none() {
        assert!(ClassifierConfig::new(CURRENT_UID).project_roots.is_empty());
        return;
    }

    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "no_default_project_root_when_home_is_unset"])
        .env_remove("HOME")
        .env_remove("USERPROFILE")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&child.stdout);
    assert!(
        child.status.success() && stdout.contains("1 passed"),
        "{stdout}{}",
        String::from_utf8_lossy(&child.stderr)
    );
}

#[test]
fn git_worktree_resolves_project_name_to_main_repository() {
    let fixture = Fixture::new();
    let root = project_root(&fixture);
    let main_repo = root.join("main-repo");
    let worktree_git_dir = main_repo.join(".git/worktrees/feature-lane");
    fs::create_dir_all(&worktree_git_dir).unwrap();
    git_directory(&main_repo.join(".git"));
    fs::write(
        worktree_git_dir.join("HEAD"),
        "ref: refs/heads/feature-lane\n",
    )
    .unwrap();
    fs::write(worktree_git_dir.join("commondir"), "../..\n").unwrap();

    let worktree = root.join("lanes/feature-lane");
    let worktree_src = worktree.join("src");
    fs::create_dir_all(&worktree_src).unwrap();
    fs::write(
        worktree.join(".git"),
        format!("gitdir: {}\n", worktree_git_dir.display()),
    )
    .unwrap();

    let socket = listener(vec![Owner {
        cwd: Some(worktree_src),
        ..owner()
    }]);

    assert_eq!(
        config(vec![root]).classify(&socket),
        expected(Kind::Ours, Some("main-repo"))
    );
}

#[test]
fn git_marker_requires_a_valid_common_directory_and_head() {
    let fixture = Fixture::new();
    let root = fixture.path();
    let repo = root.join(".git");
    git_directory(&repo);
    fs::write(repo.join("commondir"), "../missing\n").unwrap();
    assert!(!is_git_top_level(root));
    fs::write(repo.join("commondir"), ".\n").unwrap();
    fs::write(repo.join("HEAD"), "not a reference\n").unwrap();
    assert!(!is_git_top_level(root));
    fs::write(repo.join("HEAD"), "a".repeat(40)).unwrap();
    assert!(is_git_top_level(root));
}

#[cfg(unix)]
#[test]
fn gitfile_preserves_spaces_in_the_directory_name() {
    let fixture = Fixture::new();
    let root = fixture.path();
    git_directory(&root.join("elsewhere"));
    fs::write(root.join(".git"), "gitdir: elsewhere \r\n").unwrap();
    assert!(!is_git_top_level(root));
    git_directory(&root.join("elsewhere "));
    assert!(is_git_top_level(root));
}
