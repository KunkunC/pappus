# Pappus — AI 代理软件使用指南（Agent Skill）

> 本文件面向 AI agent：说明如何理解、控制与排查 Pappus 代理客户端。所有控制能力默认只读；写操作需启动 MCP 时加 `--allow-write`。

## 是什么

Pappus 是轻量跨平台（macOS arm64 / Linux x86_64）Trojan / Shadowsocks 代理客户端，基于 Tauri 2 + Rust + sing-box。三层结构：`pappus-core`（业务与诊断）、`pappus-cli`（命令行）、`pappus-gui`（桌面界面）。

## 核心概念

- **模式（mode）**：`local`（直连，不跑代理）/ `manual`（仅本地 SOCKS/HTTP 端口）/ `pac`（系统代理指向本地 PAC）/ `global`（系统代理指向本地端口）
- **内核（sing-box）**：子进程，监听混合端口（HTTP + SOCKS5 同端口），默认 1087（可配置）
- **系统代理**：macOS 用 `networksetup`（无需 root）；Linux 用 gsettings / kwriteconfig
- **配置**：JSON，路径 macOS `~/Library/Application Support/pappus/config.json`，Linux `~/.config/pappus/config.json`

## 如何控制与排查

1. **先诊断，再动作**：优先运行 `pappus diagnose --json` 或 MCP `diagnose` 工具，得到结构化报告（mode / kernel / systemProxyConsistent / server latency / recentErrors / traffic）。
2. **按链路分诊**：
   - 本机：看 `systemProxyConsistent`。不一致 → 系统代理被外部清掉，调 `set_mode` 重新应用或提示用户。
   - 内核：看 `kernelRunning`。false 或 `lastExit` 非空 → 内核未运行/崩溃，尝试重启（GUI 看护会自动处理）。
   - 服务器：看 `server.latencyMs` 与 `recentErrors`（`dial ... timeout` / `connection reset`）→ 节点不可达或证书问题（`allowInsecure`）。
3. **日志**：`get_logs` / `pappus` 日志文件 `logs/pappus.log`；JSON 格式日志可通过设置 `logs.format=json` 开启。

## 接口

- CLI：`pappus status --json` / `pappus diagnose --json` / `pappus servers list --json` / `pappus mode set <local|manual|pac|global>`
- MCP（推荐 agent 使用）：stdio JSON-RPC，工具见 `REFERENCE.md`

## 安全边界

- MCP 默认只读；写工具（set_proxy / set_mode / select_server）必须 `--allow-write`
- 工具输出不包含密码
