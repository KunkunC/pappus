#!/usr/bin/env bash
set -euo pipefail
# 在打包前置阶段运行：按平台下载锁定的 sing-box 版本到 resources/sing-box/
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION_FILE="${ROOT}/resources/sing-box/VERSION"
TARGET="${ROOT}/resources/sing-box/sing-box"
VERSION="$(cat "${VERSION_FILE}")"

if [[ -x "${TARGET}" ]]; then
  CURRENT="$("${TARGET}" version 2>/dev/null | head -1 | sed 's/.*version //')"
  PLAT="$("${TARGET}" version 2>/dev/null | sed -n 's/.*Environment:.* \([a-z0-9]*\/[a-z0-9]*\).*/\1/p' | head -1)"
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64)   EXPECTED="darwin/arm64" ;;
    Darwin-x86_64)  EXPECTED="darwin/amd64" ;;
    Linux-x86_64)   EXPECTED="linux/amd64" ;;
    *)              EXPECTED="" ;;
  esac
  if [[ "${CURRENT}" == "${VERSION}" && "${PLAT}" == "${EXPECTED}" ]]; then
    echo "sing-box ${VERSION} already present, skip download"
    exit 0
  fi
fi

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64)   ASSET="sing-box-${VERSION}-darwin-arm64.tar.gz" ;;
  Darwin-x86_64)  ASSET="sing-box-${VERSION}-darwin-amd64.tar.gz" ;;
  Linux-x86_64)   ASSET="sing-box-${VERSION}-linux-amd64.tar.gz" ;;
  *) echo "unsupported platform: $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac

URL="https://github.com/SagerNet/sing-box/releases/download/v${VERSION}/${ASSET}"
TMP="$(mktemp -d)"
trap 'rm -rf "${TMP}"' EXIT
echo "downloading ${ASSET}"
curl -fL --retry 3 "${URL}" -o "${TMP}/${ASSET}"
tar -xzf "${TMP}/${ASSET}" -C "${TMP}"
find "${TMP}" -type f -name sing-box -exec cp {} "${TARGET}" \;
chmod +x "${TARGET}"
echo "sing-box ${VERSION} ready"
