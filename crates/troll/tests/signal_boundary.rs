use std::{fs, path::Path};

const FORWARD_FUNCTION: &str = "pub fn forward_stop_signal_to_own_child(";
const SEND: &str = "rustix::process::kill_process(";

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

#[test]
fn adr_0004_allows_only_one_child_signal_send_in_the_platform_function() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let platform = package.join("src/platform.rs");
    let mut sends = 0;
    for krate in fs::read_dir(package.parent().unwrap()).unwrap() {
        let src = krate.unwrap().path().join("src");
        if !src.is_dir() {
            continue;
        }
        visit_rust_sources(&src, &mut |path, source| {
            let rustix_refs = source.matches("rustix::").count();
            if path == platform {
                let (_, from_function) = source.split_once(FORWARD_FUNCTION).unwrap();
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
                let body = &body[..end];
                assert_eq!(body.matches("rustix::").count(), rustix_refs);
                assert_eq!(body.matches(SEND).count(), 1);
                sends += source.matches(SEND).count();
            } else {
                assert_eq!(rustix_refs, 0, "signal crate used in {}", path.display());
            }

            // These APIs originate SIGKILL and must stay outside production code.
            let compact: String = source.chars().filter(|ch| !ch.is_whitespace()).collect();
            for forbidden in [
                ".kill(",
                ".start_kill(",
                ".kill_on_drop(",
                "::Command::new(\"kill\")",
            ] {
                assert!(
                    !compact.contains(forbidden),
                    "{forbidden} found in {}",
                    path.display()
                );
            }
        });
    }
    assert_eq!(sends, 1, "the ADR permits one production call site");
}
