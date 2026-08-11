# Pappus（蒲羽）

轻量跨平台 Trojan / Shadowsocks 代理客户端。基于 Tauri 2 + Rust + sing-box，支持 macOS（Apple Silicon）与 Linux（x86_64），GUI 与 CLI 共用核心。

## 当前进度

M1（core + CLI）与 M2（Tauri GUI）已就绪：服务器管理、代理开关、实时日志页可用。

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
```

配置目录：`PAPPUS_CONFIG_DIR` 优先；macOS `~/Library/Application Support/pappus`，Linux `~/.config/pappus`。

## GUI（M2）

```bash
cd apps/pappus-gui
npm install
npm run tauri dev
```

首次运行需先配置 sing-box 路径：CLI 执行
`pappus servers add ...` 与配置文件中的 `singbox_bin` 字段。

## 许可证

GPL-3.0-or-later（随包分发 sing-box，其同为 GPLv3）。
