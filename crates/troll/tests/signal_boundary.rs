use std::{fs, path::Path};

const FORWARD_NAME: &str = "forward_stop_signal_to_own_child";
const FORWARD_FUNCTION: &str = "pub fn forward_stop_signal_to_own_child(";
const SEND: &str = "rustix::process::kill_process(";
const SIGNAL_UTILITIES: &[&str] = &["kill", "pkill", "killall", "skill", "xkill"];

fn visit_rust_sources(dir: &Path, visit: &mut impl FnMut(&Path, &str)) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            visit_rust_sources(&path, visit);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            visit(&path, &fs::read_to_string(&path).unwrap());
        }
    }
}

fn has_signal_utility(source: &str) -> bool {
    source.match_indices("::new(").any(|(start, constructor)| {
        let argument = &source[start + constructor.len()..];
        // Accept both ordinary and raw string spellings when scanning.
        let literal = if let Some(raw) = argument.strip_prefix('r') {
            raw.trim_start_matches('#')
        } else {
            argument
        };
        literal
            .strip_prefix('"')
            .and_then(|rest| rest.split_once('"'))
            .is_some_and(|(program, _)| {
                Path::new(program)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| SIGNAL_UTILITIES.contains(&name))
            })
    })
}

fn dependency_table(section: &str) -> Option<&str> {
    let section = section.strip_prefix("workspace.").unwrap_or(section);
    for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
        let path = if section.starts_with("target.") {
            let Some((_, path)) = section.rsplit_once(&format!(".{kind}")) else {
                continue;
            };
            path
        } else if let Some(path) = section.strip_prefix(kind) {
            path
        } else {
            continue;
        };
        if path.is_empty() {
            return Some(path);
        }
        if let Some(name) = path.strip_prefix('.') {
            return Some(name);
        }
    }
    None
}

fn has_signal_dependency(manifest: &str) -> bool {
    let banned = |name: &str| matches!(name, "nix" | "libc");
    let mut in_dependencies = false;
    for line in manifest.lines() {
        let uncommented = line.split('#').next().unwrap();
        let compact: String = uncommented
            .chars()
            .filter(|ch| !ch.is_whitespace() && !matches!(ch, '"' | '\''))
            .collect();
        if let Some(section) = compact
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            let table = dependency_table(section);
            in_dependencies = table.is_some();
            if table.is_some_and(banned) {
                return true;
            }
        } else if in_dependencies
            && (compact.split_once('=').is_some_and(|(key, _)| {
                // Also detect dotted keys, such as libc.version.
                banned(key.split('.').next().unwrap())
            }) || compact
                .split(['{', '}', ','])
                .any(|field| field.strip_prefix("package=").is_some_and(banned)))
        {
            return true;
        }
    }
    false
}

fn has_child_kill(source: &str) -> bool {
    source.contains("Child::kill(")
}

// This plain source scan is the mechanical half of ADR 0004's control.
// Reviews are the other half and verify the call's provenance and behavior.
#[test]
fn adr_0004_allows_only_one_child_signal_send_in_the_platform_function() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let platform = package.join("src/platform.rs");
    let caller = package.join("src/commands/with.rs");
    let workspace_manifest = package
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("Cargo.toml");
    assert!(
        !has_signal_dependency(&fs::read_to_string(&workspace_manifest).unwrap()),
        "direct nix or libc dependency in {}",
        workspace_manifest.display()
    );
    let mut sends = 0;
    let mut calls = 0;
    for krate in fs::read_dir(package.parent().unwrap()).unwrap() {
        let root = krate.unwrap().path();
        let manifest = root.join("Cargo.toml");
        if manifest.is_file() {
            assert!(
                !has_signal_dependency(&fs::read_to_string(&manifest).unwrap()),
                "direct nix or libc dependency in {}",
                manifest.display(),
            );
        }
        let src = root.join("src");
        if !src.is_dir() {
            continue;
        }
        visit_rust_sources(&src, &mut |path, source| {
            let forward_refs = source.matches(FORWARD_NAME).count();
            assert_eq!(
                forward_refs,
                usize::from(path == platform || path == caller),
                "forwarding function referenced in {}",
                path.display(),
            );
            // Permit only the filesystem and identity operations used for
            // publication. All other rustix references stay in the handler.
            let rustix_refs = non_file_rustix_refs(source);
            let mut outside = source.to_owned();
            if path == platform {
                let (before, from_function) = source.split_once(FORWARD_FUNCTION).unwrap();
                let (signature, body) = from_function.split_once('{').unwrap();
                assert!(signature.contains("child: &mut Child, received: StopSignal"));
                let mut depth = 1;
                let end = body
                    .char_indices()
                    .find_map(|(index, ch)| {
                        match ch {
                            '{' => depth += 1,
                            '}' => depth -= 1,
                            _ => {}
                        }
                        (depth == 0).then_some(index)
                    })
                    .unwrap();
                assert_eq!(body[..end].matches("rustix::").count(), rustix_refs);
                assert_eq!(body[..end].matches(SEND).count(), 1);
                sends += source.matches(SEND).count();
                outside = format!("{before}\n{}", &body[end + 1..]);
            } else {
                assert_eq!(rustix_refs, 0, "signal crate used in {}", path.display());
            }

            let compact: String = source.chars().filter(|ch| !ch.is_whitespace()).collect();
            if path == caller {
                assert_eq!(
                    compact
                        .matches("platform::forward_stop_signal_to_own_child(")
                        .count(),
                    1
                );
                calls += 1;
            }
            assert!(
                !has_signal_utility(&compact),
                "signal-sending executable in {}",
                path.display()
            );
            assert!(
                !has_child_kill(&compact),
                "Child::kill found in {}",
                path.display()
            );
            // These APIs originate SIGKILL and must stay outside production code.
            for forbidden in [".kill(", ".start_kill(", ".kill_on_drop("] {
                assert!(
                    !compact.contains(forbidden),
                    "{forbidden} found in {}",
                    path.display()
                );
            }
            let outside: String = outside.chars().filter(|ch| !ch.is_whitespace()).collect();
            for forbidden in [
                "libc::kill",
                "nix::sys::signal",
                "signal::kill",
                "kill_process_group",
                "rustix::process::kill",
            ] {
                assert!(
                    !outside.contains(forbidden),
                    "{forbidden} found outside the forwarding function in {}",
                    path.display()
                );
            }
        });
    }
    assert_eq!(sends, 1, "the ADR permits one production send");
    assert_eq!(calls, 1, "the ADR permits one forwarding call site");
}

#[test]
fn signal_dependency_scan_covers_direct_renamed_and_target_dependencies() {
    for manifest in [
        "[dependencies]\nlibc = '0.2'",
        "[dev-dependencies]\nwrapper = { package = 'nix', version = '0.32' }",
        "[target.'cfg(unix)'.build-dependencies]\n\"libc\" = '0.2'",
        "[target.'cfg(unix)'.dev-dependencies.wrapper]\npackage = 'nix'",
        "[dependencies.nix]\nversion = '0.32'",
    ] {
        assert!(has_signal_dependency(manifest), "{manifest}");
    }
    assert!(!has_signal_dependency(
        "[package.metadata]\nlibc = '0.2'\n[dependencies]\nnix-helper = '1'"
    ));
}

#[test]
fn signal_utility_scan_covers_short_qualified_and_aliased_constructors() {
    for program in SIGNAL_UTILITIES {
        assert!(has_signal_utility(&format!("Command::new(\"{program}\")")));
    }
    assert!(has_signal_utility(
        r##"std::process::Command::new(r#"kill"#)"##
    ));
    assert!(has_signal_utility(r#"Process::new("pkill")"#));
    assert!(!has_signal_utility(r#"Command::new("kill-helper")"#));
}

#[test]
fn signal_dependency_scan_covers_workspace_dependencies() {
    for manifest in [
        "[workspace.dependencies]\nnix = '0.32'",
        "[workspace.dependencies]\nwrapper = { package = 'libc', version = '0.2' }",
        "[workspace.dependencies.wrapper]\npackage = 'nix'",
    ] {
        assert!(has_signal_dependency(manifest), "{manifest}");
    }
    assert!(!has_signal_dependency(
        "[workspace.dependencies]\nnix-helper = '1'"
    ));
}

#[test]
fn signal_utility_scan_covers_program_paths() {
    for program in [
        "/bin/kill",
        "/usr/bin/pkill",
        "./tools/killall",
        "tools/skill",
        "../xkill",
    ] {
        assert!(has_signal_utility(&format!("Command::new(\"{program}\")")));
    }
    assert!(!has_signal_utility(r#"Command::new("/bin/kill-helper")"#));
}

#[test]
fn child_kill_scan_covers_associated_calls() {
    assert!(has_child_kill("Child::kill(&mutchild)"));
    assert!(has_child_kill("std::process::Child::kill(&mutchild)"));
    assert!(!has_child_kill("Child::kill_on_drop(&mutchild)"));
}

fn non_file_rustix_refs(source: &str) -> usize {
    let compact: String = source.chars().filter(|ch| !ch.is_whitespace()).collect();
    compact
        .replace("rustix::fs::", "")
        .replace("rustix::io::Errno::", "")
        .replace("rustix::process::geteuid()", "")
        .matches("rustix::")
        .count()
}

#[test]
fn filesystem_imports_do_not_exempt_other_rustix_calls() {
    assert_eq!(
        non_file_rustix_refs("use rustix::fs::openat; rustix::process::geteuid()"),
        0
    );
    assert_eq!(
        non_file_rustix_refs("use rustix::fs::openat; use rustix :: process :: kill_process;"),
        1
    );
    assert_eq!(non_file_rustix_refs("use rustix::{fs, process};"), 1);
}
