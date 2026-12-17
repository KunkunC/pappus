# Pappus（蒲羽）

轻量跨平台代理客户端，基于 Tauri 2、Rust 和 sing-box。macOS 支持 Apple Silicon，Linux 目标为 x86_64。桌面端、CLI 与 MCP 共用节点和配置。

## 0.2.0 · 订阅和节点

1. 在「订阅」点「添加订阅」，粘贴 HTTP 或 HTTPS 地址，名称可留空。首次导入成功后会打开该来源的节点列表。没有已选节点时预选第一项，导入本身不会开启代理。
2. 在「节点」按名称、协议、地址或来源筛选。点击节点名称选中，或从菜单栏「节点」子菜单切换。运行中会重启内核并检查本地端口，已有连接可能短暂中断。新配置启动失败时尝试恢复刚才的连接。只有内核启动和本地监听就绪，并不能证明远端节点能访问目标网站。
3. 在「连接」选择模式，点击电源开启。希望浏览器使用代理时，选择「全局」或按规则分流的「PAC」，并按系统提示授权。「本地端口」只开放 HTTP 和 SOCKS5 端口，需要在使用代理的应用中手动填写地址。「直连」停止内核。在直连状态点击电源会切到本地端口模式。
4. 「订阅」支持展开预览、刷新、改名、换链接和删除。编辑时地址留空会保留原链接。默认每 12 小时到期，应用启动时及运行期间每 15 分钟检查一次，设置为 0 可关闭自动刷新。下载、解析失败时保留原有节点。若刷新或删除会移除正在使用的节点，先切到其他节点或关闭代理。
5. 「全部测试」只测当前筛选结果的 TCP 连接时间，最多同时测试 6 个节点。它无法验证账号、TLS、代理出口或实际带宽，使用 UDP 的 Hysteria2 即使可用也可能显示超时。

支持含 `proxies` 的 Clash/Mihomo YAML、逐行分享链接和标准或 URL-safe Base64，包含换行、缺少填充和 gzip 响应。支持 Trojan、Shadowsocks、VLESS、VMess 和 Hysteria2，覆盖常用的 WebSocket、gRPC、VLESS Reality 等参数。仅导入节点，保留 Pappus 的本机设置。不会执行远程规则、下载二级 `proxy-providers` 或导入 Clash 策略组。仅含策略组或外部提供商的配置须改用直接包含节点的链接。SS 插件、SSR、TUIC、WireGuard 等不支持的条目会跳过。响应解压前后均限制为 8 MiB。

服务商返回 `Subscription-Userinfo` 时显示用量、额度和到期日。网址在订阅列表中只显示主机，配置文件含完整链接与明文凭据，保存时限制为当前用户读写。优先使用受信任的 HTTPS 地址。请勿分享配置文件、订阅令牌、节点二维码或包含凭据的截图。

## 内核与外观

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
pappus servers select <id>
pappus servers remove <id>
pappus servers update <id> [--name <n>] [--host <h>] [--port <p>] [--password <p>]
pappus mode set <global|pac|manual|local>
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

命令行添加订阅后，需要再用 `subscription refresh` 拉取。运行 `servers list --json` 获取节点 ID，用 `servers select` 保存选择。CLI 的配置写入供下次启动使用，运行中的切换请使用桌面端或托盘。

## 桌面端

```bash
cd apps/pappus-gui
npm ci
bash ../../scripts/ensure-singbox.sh
mkdir -p src-tauri/resources/sing-box
cp ../../resources/sing-box/sing-box src-tauri/resources/sing-box/
cp ../../resources/gfwlist.txt src-tauri/resources/
npm run tauri dev
```

在已安装前端依赖、准备好内核和资源的项目根目录运行 `bash scripts/check.sh`。检查包含格式、静态分析、核心与命令行测试、前端类型和构建检查、桌面端离线回环转发测试。后者使用临时配置和两个本机 Shadowsocks 入口验证切换和回滚，不修改系统代理。

### 桌面功能

- **PAC 模式**：`resources/gfwlist.txt` 快照（base64 原文，运行时解码）+ 设置页自定义规则生成 PAC，
  本地 `http://127.0.0.1:<pac_port>/proxy.pac` 提供服务；PAC 模式系统代理指向它。
- **系统代理**：macOS 经 `networksetup`（`osascript` 授权弹窗）设置/还原 web、secure、socks 与
  自动代理；Linux 支持 GNOME（gsettings）与 KDE（kwriteconfig6）。CLI `proxy apply/clear` 可
  `--dry-run` 预览命令，`run` 已集成 ProxyRuntime。
- **托盘**：菜单栏图标提供代理开关、模式子菜单、服务器子菜单、打开主窗口与退出；关闭主窗口隐藏到托盘。
- **设置页**：代理模式、混合/PAC 端口、监听地址、UDP、GFWList 开关、自定义规则、语言、日志级别，
  保存后写入配置。仅在代理运行时应用相应的系统代理设置。
- **i18n**：简体中文 / English 双语，设置页即时切换并持久化。

- **二维码**：`pappus qr generate` 生成 PNG，`pappus qr decode` 解码；GUI 弹窗支持
  生成分享二维码、相机扫码与图片文件导入，扫码结果可直接保存为服务器。
- **延迟**：列表延迟列（毫秒/超时）、单节点测试与 Test All。
- **打包**：图标由 `tools/gen-icon` 生成 1024 源图并经 `tauri icon` 派生全套图标；
  macOS dmg 由本机构建，Linux deb / AppImage 由 CI 矩阵构建并上传 artifacts。

### Linux 打包

在安装了 Rust 1.87、Node.js 20 和 Tauri 系统依赖的 Ubuntu x86_64 上解包。以下命令在源代码根目录执行。打包脚本会下载对应平台的 sing-box。

```bash
sudo apt-get install -y build-essential pkg-config libssl-dev libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
cd apps/pappus-gui
npm ci
npx tauri build --bundles deb,appimage
```

### macOS 打包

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
