# PRD：连接可视化 + AI 接入（AI-native Proxy）

- 文档版本：v0.1（草稿，待评审）
- 日期：2026-08-13
- 状态：待评审
- 上游文档：[迭代需求整理](../iteration-notes.md)、[技术方案](../technical/2026-08-11-pappus-technical-design.md)

## 1. 执行摘要

**问题陈述**

- 排障链路不透明：代理打不开时，用户无法直观判断是本机（系统代理）、内核（sing-box）还是服务器（Trojan/SS 节点）哪一环出了问题。
- 现有 agent 生态无法直接控制或了解 Pappus 的运行状态：没有标准接口供 AI 读取状态、诊断、控制，也没有面向 agent 的自述文档。

**解决方案**

1. **连接可视化**：新增「连接」页，展示 本机 → 内核 → 服务器 三节点实时链路，配合流畅动画与状态色，让故障节点一眼可见。
2. **AI 接入（AI-native proxy）**：把 Pappus 暴露为标准基础设施——stdio MCP 服务器（只读默认 + 写操作门控）、`skills/pappus` agent 文档、`pappus diagnose --json` 结构化诊断、JSON lines 结构化日志。

**成功标准（可量化）**

| # | 指标 | 目标 |
| --- | --- | --- |
| K1 | 拓扑状态反映延迟 | 节点状态变化（内核退出/服务器超时/系统代理漂移）≤5s 反映到界面 |
| K2 | 刷新频率 | 流量速率 ≤1s；服务器延迟 ≤5s |
| K3 | MCP 工具数 | 只读工具 ≥7 个；写工具默认关闭，`--allow-write` 启用 |
| K4 | agent 全流程 | 通过 skills + MCP，agent 完成"看状态 → 诊断 → 切模式" ≤3 步工具调用 |
| K5 | 诊断稳定性 | `pappus diagnose --json` 输出 schema 版本化，字段不随版本破坏性变更 |

## 2. 用户体验与功能

### 2.1 用户画像

| 画像 | 场景 | 核心诉求 |
| --- | --- | --- |
| 个人用户 | 日常代理排障 | 一眼定位"是本机/内核/服务器哪一环" |
| Agent 软件 | 自动控制与排查 | 通过标准接口读取状态、诊断、控制代理 |
| AI/开发者 | 分析与自我迭代 | 结构化诊断与日志，便于自动化分析 |

### 2.2 用户故事与验收标准

**US-1 拓扑观察**

> 作为用户，我想在「连接」页看到本机/内核/服务器三节点的实时状态，以便定位故障节点。

- AC：三节点链路图，状态色 = 正常（绿）/ 异常（红）/ 未知（灰）
- AC：流量流光动画随实时速率联动；`prefers-reduced-motion` 时禁用
- AC：任意节点异常时高亮并在节点详情展示原因
- AC：深浅色自适应，风格与现有 UI 一致

**US-2 节点详情**

> 作为用户，我想点开节点查看细节，以确认具体指标。

- AC：本机节点显示代理开关、系统代理一致性、本地端口
- AC：内核节点显示进程状态、启动时长、上传/下载速率、连接数
- AC：服务器节点显示名称/IP、延迟、TLS 握手状态、最近错误

**US-3 Agent 只读接入**

> 作为 AI agent，我想通过 MCP 读取 Pappus 状态/日志/诊断，以了解运行情况。

- AC：MCP stdio 服务器提供 `get_status`、`get_traffic`、`list_servers`、`test_latency`、`get_logs`、`get_kernel_info`、`diagnose`
- AC：协议为 JSON-RPC（initialize / tools/list / tools/call），本地 stdio 运行
- AC：只读工具无需授权即可调用

**US-4 Agent 写控制（可选）**

> 作为 AI agent，我想在授权后控制代理开关/模式/服务器，以辅助自动化任务。

- AC：`set_proxy`、`set_mode`、`select_server` 仅在 `--allow-write` 时注册
- AC：写操作返回结构化结果并写入审计日志

**US-5 自我诊断**

> 作为 AI/开发者，我想用 `pappus diagnose --json` 获取结构化报告，以自动分析并推动迭代。

- AC：报告包含配置摘要、内核状态、系统代理一致性、最近错误、服务器延迟
- AC：schema 版本化（`"schema": "diagnose.v1"`）
- AC：日志可切换 JSON lines 模式（`logs.format=json`）

**US-6 Skills 文档**

> 作为 agent，我想阅读 `skills/pappus` 了解架构、控制方式与排障流程。

- AC：提供 `SKILL.md` + 参考文档，含架构说明、CLI/MCP 用法
- AC：含故障排查决策树（先 `diagnose`，再按 本机/内核/服务器 分诊）

### 2.3 非目标（本版不做）

- 内置 AI 聊天界面
- 云端 AI 服务 / 遥测上传
- TUN、自动更新、Windows 支持
- MCP 的 HTTP/SSE 传输（后续迭代）

## 3. AI 系统需求

### 3.1 工具需求

| 工具 | 输入 | 输出 |
| --- | --- | --- |
| `get_status` | 无 | 模式、开关、内核状态、系统代理一致性、流量 |
| `get_traffic` | 无 | 累计 up/down 字节 |
| `list_servers` | 无 | 服务器列表（脱敏：不返回密码） |
| `test_latency` | serverId | 延迟 ms 或失败原因 |
| `get_logs` | limit, level | 日志行（清理后文本） |
| `get_kernel_info` | 无 | 版本/架构/来源 |
| `diagnose` | 无 | 结构化诊断报告（diagnose.v1） |
| `set_proxy` / `set_mode` / `select_server` | 参数 | 操作结果；仅 `--allow-write` 时启用 |

### 3.2 评测策略

- 用一组排障场景脚本验证：如"代理已开但打不开 Google"→ 期望 agent 调用 `get_status` + `diagnose`，正确指出系统代理一致性或服务器延迟问题
- 验证 MCP 工具调用成功/失败语义、参数校验、审计日志落盘
- 验证 `diagnose --json` 在正常/异常（内核退出、服务器超时、系统代理漂移）三种状态下输出准确

## 4. 技术规格

### 4.1 架构概览

```mermaid
flowchart LR
    GUI["GUI 连接可视化页"] --> CMD["get_diagram_state()"]
    AGENT["Agent (Codex/Claude 等)"] --> MCP["pappus-mcp (stdio JSON-RPC)"]
    CLI["pappus diagnose / pappus mcp"] --> CORE["core"]
    SKILL["skills/pappus"] --> AGENT
    CMD --> CORE
    MCP --> CORE
    CORE --> SB["sing-box"]
```

- core 新增 `diagnose` 模块：聚合配置、内核、系统代理一致性、最近错误、延迟
- GUI 新增 `ConnectionView` 与 `get_diagram_state` 命令（1s 刷新）
- `crates/pappus-mcp`：手写最小 MCP 子集（initialize / tools/list / tools/call / notifications）
- CLI：`pappus diagnose [--json]`、`pappus mcp [--allow-write]`
- `skills/pappus/`：SKILL.md + REFERENCE.md

### 4.2 诊断 JSON（diagnose.v1 概要）

```json
{
  "schema": "diagnose.v1",
  "ts": "2026-08-13T12:00:00Z",
  "config": { "mode": "pac", "mixedPort": 1087, "pacPort": 8090, "selectedServer": "..." },
  "kernel": { "running": true, "uptimeSec": 3600, "version": "1.13.18" },
  "systemProxy": { "mode": "pac", "consistent": true },
  "server": { "name": "test", "host": "tro.yxwe.shop", "latencyMs": 120, "tlsOk": true },
  "recentErrors": [{ "ts": "...", "level": "ERROR", "message": "..." }],
  "traffic": { "up": 1024, "down": 2048 }
}
```

### 4.3 集成点

- 复用 core 全部模块；MCP/CLI 不重复实现业务逻辑
- 结构化日志：tracing 增加 JSON lines 输出开关（`logs.format=json`）
- 审计：写操作写入日志（`ai.audit` 标记）

### 4.4 安全与隐私

- MCP 仅 stdio（无网络监听），由本机 agent 进程拉起
- 写工具默认不注册，`--allow-write` 显式启用
- 工具输出脱敏：不返回密码、不返回完整分享链接
- 日志脱敏沿用现有规则（密码字段替换 `***`）

## 5. 风险与路线图

### 5.1 分阶段发布

| 阶段 | 内容 |
| --- | --- |
| M1 | core `diagnose` + 结构化日志 + CLI `pappus diagnose [--json]` |
| M2 | `pappus-mcp`（只读 → `--allow-write` 写工具） |
| M3 | `skills/pappus` 文档（SKILL.md + 排障决策树） |
| M4 | GUI「连接」可视化页（与 M1–M3 可并行） |

### 5.2 技术风险

| 风险 | 缓解 |
| --- | --- |
| MCP 协议版本演进 | 最小子集实现 + 版本协商；随主流 SDK 演进 |
| clash_api 连接数接口开销 | 限制轮询频率与采样；必要时降级只读流量 |
| 动画性能 | SVG 轻量流光 + `prefers-reduced-motion` 降级 |
| agent 框架 skills 格式差异 | 文档遵循主流约定（如 Anthropic Agent Skills / 通用 SKILL.md），提供 MCP 作为标准入口 |
| 诊断误判 | 阈值可配置；诊断报告注明"数据时间点"与不确定项 |

