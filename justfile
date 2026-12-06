# The local gate. There is no hosted CI workflow yet (a backlog item);
# `just ci` is what a task close-out runs.

default: ci

fmt:
    cargo fmt --all

ci:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    python3 scripts/check_links.py
