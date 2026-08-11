# Pappus（蒲羽）

轻量跨平台 Trojan / Shadowsocks 代理客户端。基于 Tauri 2 + Rust + sing-box，支持 macOS（Apple Silicon）与 Linux（x86_64），GUI 与 CLI 共用核心。

## 当前进度

M1–M4 已就绪，首发功能完成：
服务器管理、代理开关、实时日志页、GFWList + 用户规则 PAC、macOS/Linux 系统代理、
菜单栏托盘常驻、设置页与中英双语、订阅管理（URL 拉取/解析/刷新）、二维码生成/扫码导入、
延迟测试（单节点 + Test All），以及 macOS dmg / Linux deb + AppImage 打包与 CI 产物。

## v1.1：开箱即用

- sing-box 内核随包捆绑（当前锁定 **1.13.18**），安装即用，无需手动下载或配置路径
- 两个平台各自携带对应架构的内核（macOS arm64 / Linux x86_64）
- 设置页"关于"显示内核版本与架构；CLI 执行 `pappus status --json` 可查看
- 外观支持「跟随系统 / 浅色 / 深色」三态，默认跟随系统，设置页即时切换并持久化

构建时如需重新下载内核（需可访问 GitHub）：`bash scripts/ensure-singbox.sh`；国内网络可先 `export https_proxy=http://127.0.0.1:1087 http_proxy=http://127.0.0.1:1087`。

## 构建

```bash
cargo build --workspace
cargo test --workspace
```

## CLI

```bash
pappus run --singbox-bin <path>
pappus servers add trojan <name> <host> <port> <password> [--sni <sni>]
pappus servers list --json
pappus servers remove <id>
pappus servers update <id> [--name <n>] [--host <h>] [--port <p>] [--password <p>]
pappus mode set <global|pac|manual>
pappus config validate
pappus status --json
pappus proxy apply [--mode <global|pac|manual>] [--dry-run]
pappus proxy clear [--dry-run]
pappus subscription add <name> <url>
pappus subscription list --json
pappus subscription refresh <id>
pappus subscription remove <id>
pappus qr generate <server-id> --output qr.png
pappus qr decode qr.png
```

配置目录：`PAPPUS_CONFIG_DIR` 优先；macOS `~/Library/Application Support/pappus`，Linux `~/.config/pappus`。

## GUI（M2/M3）

```bash
cd apps/pappus-gui
npm install
npm run tauri dev
```

首次运行需先配置 sing-box 路径：CLI 执行
`pappus servers add ...` 与配置文件中的 `singbox_bin` 字段。

### M3 功能

- **PAC 模式**：`resources/gfwlist.txt` 快照（base64 原文，运行时解码）+ 设置页自定义规则生成 PAC，
  本地 `http://127.0.0.1:<pac_port>/proxy.pac` 提供服务；PAC 模式系统代理指向它。
- **系统代理**：macOS 经 `networksetup`（`osascript` 授权弹窗）设置/还原 web、secure、socks 与
  自动代理；Linux 支持 GNOME（gsettings）与 KDE（kwriteconfig6）。CLI `proxy apply/clear` 可
  `--dry-run` 预览命令，`run` 已集成 ProxyRuntime。
- **托盘**：菜单栏图标提供代理开关、模式子菜单、服务器子菜单、打开主窗口与退出；关闭主窗口隐藏到托盘。
- **设置页**：代理模式、混合/PAC 端口、监听地址、UDP、GFWList 开关、自定义规则、语言、日志级别，
  保存后写入配置；切换模式即时应用系统代理。
- **i18n**：简体中文 / English 双语，设置页即时切换并持久化。

### M4 功能

- **订阅**：CLI 与 GUI 均可添加/刷新/删除订阅；解析纯文本与 base64 编码的订阅内容；
  刷新失败保留旧节点；订阅节点可展开查看（GUI）。
- **二维码**：`pappus qr generate` 生成 PNG，`pappus qr decode` 解码；GUI 弹窗支持
  生成分享二维码、相机扫码与图片文件导入，扫码结果可直接保存为服务器。
- **延迟**：列表延迟列（毫秒/超时）、单节点测试与 Test All。
- **打包**：图标由 `tools/gen-icon` 生成 1024 源图并经 `tauri icon` 派生全套图标；
  macOS dmg 由本机构建，Linux deb / AppImage 由 CI 矩阵构建并上传 artifacts。

### 打包

```bash
# macOS（本机，Apple Silicon）
cd apps/pappus-gui
npx tauri build --bundles dmg
# 产物：src-tauri/target/release/bundle/dmg/*.dmg
```

Linux deb / AppImage 由 CI（`.github/workflows/ci.yml`）构建，产物在 GitHub Actions
Artifacts 中下载。图标源再生成：

```bash
cargo run -p gen-icon
cd apps/pappus-gui && npx tauri icon src-tauri/icons/icon-source.png
```

## 许可证

GPL-3.0-or-later（随包分发 sing-box，其同为 GPLv3）。
