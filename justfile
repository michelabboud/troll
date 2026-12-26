# Local acceptance gate. Native CI also exercises installers and platform probes.

default: ci

fmt:
    cargo fmt --all

ci:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    python3 scripts/test_installer.py
    python3 scripts/check_links.py
