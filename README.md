# Pappus（蒲羽）

轻量跨平台 Trojan / Shadowsocks 代理客户端。基于 Tauri 2 + Rust + sing-box，支持 macOS（Apple Silicon）与 Linux（x86_64），GUI 与 CLI 共用核心。

## 当前进度

M1（core + CLI）、M2（Tauri GUI）与 M3（PAC / 系统代理 / 托盘 / 设置 / i18n）已就绪：
服务器管理、代理开关、实时日志页、GFWList + 用户规则 PAC、macOS/Linux 系统代理、
菜单栏托盘常驻、设置页与中英双语可用。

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

## 许可证

GPL-3.0-or-later（随包分发 sing-box，其同为 GPLv3）。
