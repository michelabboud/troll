#!/bin/sh
# Install troll (Linux x86_64 / arm64, macOS arm64 / x86_64) from GitHub Releases
# with mandatory SHA-256 verification.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/michelabboud/troll/main/scripts/install.sh | sh
#
# Optional environment variables:
#   TROLL_VERSION     Tag to install (e.g. v0.3.2). Defaults to latest release.
#   TROLL_INSTALL_DIR Destination directory. Defaults to "$HOME/.local/bin".

set -eu

REPO="michelabboud/troll"
INSTALL_DIR="${TROLL_INSTALL_DIR:-${HOME}/.local/bin}"

need_cmd() {
    if ! command -v "$1" >/dev/null 2>&1; then
        printf 'error: required command not found: %s\n' "$1" >&2
        exit 1
    fi
}

need_cmd curl
need_cmd tar
need_cmd mktemp

OS="$(uname -s)"
ARCH="$(uname -m)"

case "${OS}:${ARCH}" in
    Linux:x86_64|Linux:amd64)
        ASSET="x86_64-linux"
        ;;
    Linux:aarch64|Linux:arm64)
        ASSET="aarch64-linux"
        ;;
    Darwin:arm64|Darwin:aarch64)
        ASSET="aarch64-macos"
        ;;
    Darwin:x86_64|Darwin:amd64)
        ASSET="x86_64-macos"
        ;;
    *)
        printf 'error: no prebuilt archive for %s/%s (try: cargo install troll --locked)\n' "$OS" "$ARCH" >&2
        exit 1
        ;;
esac

if [ -n "${TROLL_VERSION:-}" ]; then
    TAG="$TROLL_VERSION"
    case "$TAG" in
        v*) ;;
        *) TAG="v${TAG}" ;;
    esac
else
    # Resolve the latest release tag via redirect without requiring jq or API tokens.
    LATEST_URL="$(curl -fsSLI -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest")"
    TAG="${LATEST_URL##*/}"
    case "$TAG" in
        v*) ;;
        *)
            printf 'error: could not resolve latest release tag from %s\n' "$LATEST_URL" >&2
            exit 1
            ;;
    esac
fi

ARCHIVE="troll-${TAG}-${ASSET}.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/${TAG}"

TMPDIR_WORK="$(mktemp -d)"
trap 'rm -rf "$TMPDIR_WORK"' EXIT INT TERM

printf 'Downloading %s...\n' "$ARCHIVE"
curl -fsSL "${BASE_URL}/${ARCHIVE}" -o "${TMPDIR_WORK}/${ARCHIVE}"
curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMPDIR_WORK}/SHA256SUMS.txt"

EXPECTED="$(awk -v file="$ARCHIVE" '$2 == file { print $1 }' "${TMPDIR_WORK}/SHA256SUMS.txt")"
if [ -z "$EXPECTED" ]; then
    printf 'error: checksum for %s not found in SHA256SUMS.txt\n' "$ARCHIVE" >&2
    exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
    ACTUAL="$(sha256sum "${TMPDIR_WORK}/${ARCHIVE}" | awk '{ print $1 }')"
elif command -v shasum >/dev/null 2>&1; then
    ACTUAL="$(shasum -a 256 "${TMPDIR_WORK}/${ARCHIVE}" | awk '{ print $1 }')"
else
    printf 'error: neither sha256sum nor shasum found to verify download\n' >&2
    exit 1
fi

if [ "$ACTUAL" != "$EXPECTED" ]; then
    printf 'error: SHA-256 mismatch for %s\n  expected: %s\n  actual:   %s\n' "$ARCHIVE" "$EXPECTED" "$ACTUAL" >&2
    exit 1
fi
printf 'Verified SHA-256: %s\n' "$ACTUAL"

mkdir -p "${TMPDIR_WORK}/pkg" "$INSTALL_DIR"
tar -xzf "${TMPDIR_WORK}/${ARCHIVE}" -C "${TMPDIR_WORK}/pkg"

DEST="${INSTALL_DIR}/troll"
STAGED="$(mktemp "${INSTALL_DIR}/.troll.tmp.XXXXXX")"
trap 'rm -f "$STAGED"; rm -rf "$TMPDIR_WORK"' EXIT INT TERM
cp "${TMPDIR_WORK}/pkg/troll" "$STAGED"
chmod 755 "$STAGED"

if [ "$OS" = "Darwin" ] && command -v xattr >/dev/null 2>&1; then
    xattr -d com.apple.quarantine "$STAGED" 2>/dev/null || true
fi

VERSION="$("$STAGED" --version)"
if [ "$VERSION" != "troll ${TAG#v}" ] || [ -d "$DEST" ]; then
    printf 'error: cannot install %s at %s (expected troll %s)\n' "$VERSION" "$DEST" "${TAG#v}" >&2
    exit 1
fi
mv -f "$STAGED" "$DEST"
printf 'Installed %s (%s)\n' "$DEST" "$VERSION"

case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
        printf '\nNote: %s is not on your PATH. Add it with:\n' "$INSTALL_DIR"
        printf '  export PATH="%s:$PATH"\n' "$INSTALL_DIR"
        ;;
esac
