# Pappus（蒲羽）

轻量跨平台 Trojan / Shadowsocks 代理客户端。基于 Tauri 2 + Rust + sing-box，支持 macOS（Apple Silicon）与 Linux（x86_64），GUI 与 CLI 共用核心。

## 当前进度

M1（core + CLI）已就绪，GUI（Tauri）在 M2 开始。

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

## 许可证

GPL-3.0-or-later（随包分发 sing-box，其同为 GPLv3）。
