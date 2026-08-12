#!/usr/bin/env bash
set -euo pipefail
# usage: scripts/fetch-singbox.sh <version> <arch>   arch: arm64 | x64
VERSION="${1:?usage: fetch-singbox.sh <version> <arch>}"
ARCH="${2:?usage: fetch-singbox.sh <version> <arch>}"
case "$(uname -s)-${ARCH}" in
  Darwin-arm64)   ASSET="sing-box-${VERSION}-darwin-arm64.tar.gz" ;;
  Darwin-x86_64)  ASSET="sing-box-${VERSION}-darwin-amd64.tar.gz" ;;
  Linux-x86_64)   ASSET="sing-box-${VERSION}-linux-amd64.tar.gz" ;;
  *) echo "unsupported platform: $(uname -s) ${ARCH}" >&2; exit 1 ;;
esac
URL="https://github.com/SagerNet/sing-box/releases/download/v${VERSION}/${ASSET}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "${ROOT}/resources/sing-box"
TMP="$(mktemp -d)"
curl -fL "${URL}" -o "${TMP}/${ASSET}"
tar -xzf "${TMP}/${ASSET}" -C "${TMP}"
find "${TMP}" -type f -name sing-box -exec chmod +x {} \; -exec cp {} "${ROOT}/resources/sing-box/sing-box" \;
echo "${VERSION}" > "${ROOT}/resources/sing-box/VERSION"
rm -rf "${TMP}"
