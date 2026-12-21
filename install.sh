#!/bin/sh
# lanbeam installer: downloads a prebuilt static binary from GitHub releases.
set -eu

REPO="Akul1a/lanbeam"
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"

need() {
	command -v "$1" >/dev/null 2>&1 || {
		echo "error: '$1' is required but not installed" >&2
		exit 1
	}
}

need curl
need tar

os="$(uname -s)"
arch="$(uname -m)"

case "$os" in
	Linux) ;;
	*) echo "error: lanbeam provides Linux builds only (detected $os)" >&2; exit 1 ;;
esac

case "$arch" in
	x86_64|amd64) target="x86_64-unknown-linux-musl" ;;
	aarch64|arm64) target="aarch64-unknown-linux-musl" ;;
	*) echo "error: unsupported architecture: $arch" >&2; exit 1 ;;
esac

version="${LANBEAM_VERSION:-}"
if [ -z "$version" ]; then
	version="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
		| grep -o '"tag_name": *"v[^"]*"' | head -n1 | sed 's/.*"v//; s/"$//')"
fi
[ -n "$version" ] || { echo "error: could not determine latest version" >&2; exit 1; }

archive="lanbeam-${version}-${target}.tar.gz"
url="https://github.com/${REPO}/releases/download/v${version}/${archive}"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "→ downloading ${archive}"
curl -fsSL "$url" -o "${tmp}/${archive}"
tar -xzf "${tmp}/${archive}" -C "$tmp"

echo "→ installing to ${INSTALL_DIR}"
if [ -w "$INSTALL_DIR" ]; then
	install -Dm0755 "${tmp}/lanbeam" "${INSTALL_DIR}/lanbeam"
else
	sudo install -Dm0755 "${tmp}/lanbeam" "${INSTALL_DIR}/lanbeam"
fi

echo "✓ lanbeam v${version} installed to ${INSTALL_DIR}/lanbeam"
