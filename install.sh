#!/usr/bin/env sh
set -eu

# termchess - one-command installer for prebuilt GitHub Release binaries.
# No Rust toolchain required. Override the release tag with VERSION=...
#
#   curl -fsSL https://raw.githubusercontent.com/SachinyadavAug20/term-chess-rust/main/install.sh | sh

REPO="SachinyadavAug20/term-chess-rust"
CRATE="termchess"
API="https://api.github.com/repos/${REPO}/releases/latest"

TAG="${VERSION:-}"

if [ -z "${TAG}" ]; then
  TAG=$(curl -fsS "${API}" | grep '"tag_name"' | sed -E 's/.*"tag_name": "([^"]+)".*/\1/')
fi

OS=$(uname -s | tr '[:upper:]' '[:lower:]')
ARCH=$(uname -m)

case "${OS}-${ARCH}" in
  linux-x86_64) TARGET="x86_64-unknown-linux-gnu" ;;
  *)
    echo "Unsupported platform: ${OS}-${ARCH}" >&2
    echo "Install from crates.io instead: cargo install ${CRATE}" >&2
    exit 1
    ;;
esac

INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"
ASSET="${CRATE}-${TAG}-${TARGET}.tar.gz"
RELEASE_URL="https://github.com/${REPO}/releases/download/${TAG}/${ASSET}"

TMPDIR=$(mktemp -d)
trap 'rm -rf "${TMPDIR}"' EXIT

echo "Downloading ${ASSET} ..."
curl -fsS -L -o "${TMPDIR}/${ASSET}" "${RELEASE_URL}"
curl -fsS -L -o "${TMPDIR}/SHA256SUMS.txt" "https://github.com/${REPO}/releases/download/${TAG}/SHA256SUMS.txt"

(cd "${TMPDIR}" && grep "${ASSET}" SHA256SUMS.txt | sha256sum -c -)

tar -xzf "${TMPDIR}/${ASSET}" -C "${TMPDIR}"

BINARY=$(find "${TMPDIR}" -name "${CRATE}" -type f | head -n 1)
[ -n "${BINARY}" ] || { echo "Binary '${CRATE}' not found in archive" >&2; exit 1; }

mkdir -p "${INSTALL_DIR}"
install -m 755 "${BINARY}" "${INSTALL_DIR}/${CRATE}"

echo "Installed ${CRATE} to ${INSTALL_DIR}/${CRATE}"
case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *) echo "Note: ${INSTALL_DIR} is not in your \$PATH. Add it to run '${CRATE}' from anywhere." ;;
esac
