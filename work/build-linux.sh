#!/usr/bin/env bash
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
export no_proxy="localhost,127.0.0.1"

echo "== apt deps =="
cat > /etc/apt/sources.list <<'EOF'
deb http://mirrors.aliyun.com/ubuntu/ jammy main restricted universe multiverse
deb http://mirrors.aliyun.com/ubuntu/ jammy-updates main restricted universe multiverse
deb http://mirrors.aliyun.com/ubuntu/ jammy-backports main restricted universe multiverse
deb http://mirrors.aliyun.com/ubuntu/ jammy-security main restricted universe multiverse
EOF
unset http_proxy https_proxy
apt-get update -qq
apt-get install -y -qq build-essential curl pkg-config libssl-dev \
  libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf file xz-utils
export http_proxy="${HTTP_PROXY:-}"
export https_proxy="${HTTPS_PROXY:-}"

echo "== rust 1.87 =="
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal \
  --default-toolchain 1.87.0 --component rustfmt --component clippy
. "$HOME/.cargo/env"
rustc -V

echo "== node 20 =="
curl -fsSL https://nodejs.org/dist/v20.19.4/node-v20.19.4-linux-x64.tar.xz \
  | tar -xJ -C /usr/local --strip-components=1
node -v && npm -v

echo "== copy workspace =="
rm -rf /tmp/ws /tmp/ws-target
mkdir -p /tmp/ws
cp -a /src/. /tmp/ws/
rm -rf /tmp/ws/target /tmp/ws/apps/pappus-gui/node_modules \
  /tmp/ws/apps/pappus-gui/src-tauri/target /tmp/ws/.git /tmp/ws/outputs
cd /tmp/ws/apps/pappus-gui
export CARGO_TARGET_DIR=/tmp/ws-target
export npm_config_cache=/tmp/npm-cache
mkdir -p "$npm_config_cache"

echo "== npm install =="
npm install --no-audit --no-fund

echo "== build deb =="
npx tauri build --bundles deb

echo "== build appimage (best effort) =="
npx tauri build --bundles appimage || echo "appimage build failed (deb is available)"

echo "== copy artifacts =="
mkdir -p /out
cp /tmp/ws-target/release/bundle/deb/*.deb /out/ 2>/dev/null || true
cp /tmp/ws-target/release/bundle/appimage/*.AppImage /out/ 2>/dev/null || true
ls -la /out
