# 技术方案：Pappus（蒲羽）轻量跨平台 Trojan / Shadowsocks 代理客户端

- 文档版本：v0.1（草稿，待评审）
- 日期：2026-08-11
- 状态：待评审
- 上游文档：[需求文档](../superpowers/specs/2026-08-11-proxy-client-requirements-design.md)、[PRD](../prd/2026-08-11-pappus-prd.md)

## 1. 设计目标与原则

1. **轻量化**：安装包 < 30MB、常驻内存 < 100MB；GUI 不捆绑重型运行时
2. **可迁移**：core / cli / gui 三层分离；同一份 JSON 配置在三端完全通用；无头服务器仅需 core + cli
3. **可扩展**：协议能力由 sing-box 提供（天然支持更多协议）；新增前端入口（如 Web/远程管理）只需复用 core 的公开接口
4. **可测试**：协议无关逻辑（解析、PAC、配置生成）与平台相关逻辑（系统代理、进程管理）解耦，便于单元测试与平台矩阵测试
5. **配置即文档**：配置文件结构稳定、可手工编辑、可备份迁移

## 2. 总体架构

### 2.1 进程视图

```mermaid
flowchart LR
    GUI["GUI 进程<br/>Tauri 2 (Rust + Vue3)"]
    CLI["CLI 进程<br/>pappus-cli"]
    CORE["core 库（进程内）"]
    SB["sing-box 子进程"]
    PAC["PAC HTTP 服务（core 内线程）"]
    SYS["系统代理配置"]

    GUI --> CORE
    CLI --> CORE
    CORE --> SB
    CORE --> PAC
    CORE --> SYS
```

- GUI 与 CLI 是 core 的两个前端，同一时刻仅一个实例可持有 sing-box 进程（锁文件互斥）
- core 以库形式编译进 GUI 与 CLI，不单独成进程
- sing-box 是唯一的外部子进程；PAC 服务在 core 进程内以 tokio 任务运行

### 2.2 目录结构

```text
pappus/
├── Cargo.toml                  # workspace
├── crates/
│   ├── pappus-core/            # 核心库（无 GUI/CLI 依赖）
│   │   └── src/
│   │       ├── config/         # 配置模型、读写、校验、迁移
│   │       ├── server/         # 服务器模型、CRUD、延迟测试
│   │       ├── share_link/     # ss:// trojan:// 解析与生成
│   │       ├── subscription/   # 订阅拉取与节点合并
│   │       ├── qrcode/         # 二维码生成与解码
│   │       ├── pac/            # PAC 生成器 + HTTP 服务
│   │       ├── backend/        # sing-box 配置生成 + 子进程管理
│   │       ├── system_proxy/   # 平台抽象 + macOS/Linux 实现
│   │       ├── logging/        # tracing 初始化、内存环、文件轮转
│   │       ├── cli/            # CLI 命令逻辑（与 clap 解耦，便于复用）
│   │       └── lib.rs
│   └── pappus-cli/             # CLI 二进制（clap 参数解析 + JSON 输出）
├── apps/
│   └── pappus-gui/             # Tauri 2 应用
│       ├── src-tauri/          # Rust：commands、tray、窗口、开机自启
│       └── src/                # Vue 3 + TypeScript + Vite 前端
├── resources/
│   ├── sing-box/               # 各平台 sing-box 二进制（构建时注入）
│   └── gfwlist.txt             # GFWList 快照
├── docs/
└── tests/                      # 跨 crate 集成测试
```

## 3. 技术选型

| 领域 | 选型 | 说明 |
| --- | --- | --- |
| 语言 | Rust（edition 2021）+ tokio | 异步运行时，跨平台 |
| GUI | Tauri 2 | 安装包小、内存低 |
| 前端 | Vue 3 + TypeScript + Vite + Pinia + vue-i18n | 生态成熟、体积适中 |
| UI 组件 | Naive UI | TypeScript 友好、按需引入、支持中英 |
| 协议内核 | sing-box（子进程） | Trojan/SS/SS2022/UDP，锁定版本基线 |
| CLI 解析 | clap 4 | 子命令 + JSON 输出 |
| 序列化 | serde / serde_json | 配置与 Tauri IPC |
| 日志 | tracing + tracing-subscriber | 自定义 layer：内存环 + 大小轮转文件 |
| 订阅拉取 | reqwest | 异步、超时可控 |
| 二维码生成 | qrcode | 输出 PNG |
| 二维码解码 | rxing | 纯 Rust，支持图片解码 |
| 锁文件 | fs2 | 跨平台文件锁 |
| 错误处理 | thiserror + anyhow | 库内结构化错误，前端按错误码翻译 |

> 依赖版本在 M1 实施时锁定到具体版本号并记录于 `Cargo.lock`；sing-box 版本基线与发布时最新稳定版保持一致并显式记录于 `resources/sing-box/VERSION`。

## 4. 配置模型

### 4.1 应用配置（`config.json`）

与需求文档 §6.4 一致，补充校验规则：

- `proxy.mixedPort`：1–65535，默认 1080
- `proxy.pacPort`：1–65535 且与 `mixedPort` 不冲突，默认 8090
- `proxy.listen`：合法 IP 地址，默认 `127.0.0.1`
- `servers[].port`：1–65535；Trojan 的 `sni` 缺省时用 `host`
- `logs.level`：`debug|info|warn|error`
- 写策略：先写临时文件再原子 rename；损坏时备份 `.bak` 后重建默认配置
- 迁移：`version` 字段驱动逐版本升级（v1 为起始版）

### 4.2 sing-box 配置生成映射

| 应用配置 | sing-box 配置 |
| --- | --- |
| `proxy.mixedPort/listen/udp` | `inbounds[0]`：`type=mixed`，`listen`、`listen_port`、`udp` |
| server（trojan） | `outbounds[0]`：`type=trojan` + `tls.server_name=sni` |
| server（shadowsocks） | `outbounds[0]`：`type=shadowsocks`，`method`、`password` |
| 选中服务器 | `route.final` = 该 outbound 的 `tag` |
| UDP | `inbounds[0].udp=true`，DNS 走代理（见 5.4） |

Trojan outbound 示例：

```json
{
  "type": "trojan",
  "tag": "server-<uuid>",
  "server": "<host>",
  "server_port": 443,
  "password": "<password>",
  "tls": { "enabled": true, "server_name": "<sni>", "alpn": ["h2", "http/1.1"] }
}
```

Shadowsocks outbound 示例：

```json
{
  "type": "shadowsocks",
  "tag": "server-<uuid>",
  "server": "<host>",
  "server_port": 8388,
  "method": "aes-256-gcm",
  "password": "<password>"
}
```

Inbound（mixed）示例：

```json
{
  "type": "mixed",
  "tag": "mixed-in",
  "listen": "127.0.0.1",
  "listen_port": 1080,
  "udp": true
}
```

生成函数为纯函数：`fn build_singbox_config(app: &AppConfig) -> serde_json::Value`，用快照测试锁定输出，sing-box 升级时先改测试再改实现。

## 5. 核心库模块设计

### 5.1 核心类型

```rust
pub enum ServerType { Trojan, Shadowsocks }

pub struct Server {
    pub id: String,            // uuid v4
    pub type_: ServerType,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub password: String,
    pub cipher: Option<String>, // SS
    pub sni: Option<String>,    // Trojan
    pub udp: bool,
}

pub enum ProxyMode { Global, Pac, Manual }

pub struct ProxySettings {
    pub mixed_port: u16,
    pub pac_port: u16,
    pub listen: IpAddr,
    pub udp: bool,
}

pub struct AppConfig {
    pub version: u32,
    pub mode: ProxyMode,
    pub proxy: ProxySettings,
    pub selected_server: Option<String>,
    pub servers: Vec<Server>,
    pub subscriptions: Vec<Subscription>,
    pub pac: PacSettings,
    pub logs: LogSettings,
    pub i18n: String,
}
```

### 5.2 模块职责与关键接口

**config**

```rust
pub struct ConfigStore { path: PathBuf }
impl ConfigStore {
    pub fn load(&self) -> Result<AppConfig, ConfigError>;
    pub fn save(&self, cfg: &AppConfig) -> Result<(), ConfigError>; // 原子写
    pub fn default_config() -> AppConfig;
}
```

**server**

```rust
pub fn add_server(cfg: &mut AppConfig, server: Server) -> Result<(), ServerError>;
pub fn update_server(cfg: &mut AppConfig, server: Server) -> Result<(), ServerError>;
pub fn remove_server(cfg: &mut AppConfig, id: &str) -> Result<(), ServerError>;
pub async fn test_latency(host: &str, port: u16, timeout: Duration) -> Result<Duration, LatencyError>;
```

**share_link**

```rust
pub fn parse_share_link(input: &str) -> Result<Server, ShareLinkError>;
pub fn generate_share_link(server: &Server) -> Result<String, ShareLinkError>;
```

支持格式：`ss://`（SIP002 base64 与 legacy）、`trojan://`（URI 参数：`sni`、`allowInsecure` 等）。解析失败返回结构化错误（`InvalidScheme`/`MissingField`/`UnsupportedCipher`…），前端按错误码翻译文案，不输出密码。

**subscription**

```rust
pub struct Subscription {
    pub id: String,
    pub name: String,
    pub url: String,
    pub nodes: Vec<Server>,
    pub updated_at: Option<String>,
}

pub async fn fetch_subscription(
    url: &str,
    timeout: Duration,
) -> Result<Vec<Server>, SubscriptionError>;
```

首发支持订阅内容格式：纯文本链接列表、base64 编码的链接列表；Clash YAML 订阅列入 v1.1。

**qrcode**

```rust
pub fn generate_qrcode_png(server: &Server) -> Result<Vec<u8>, QrError>;
pub fn decode_qrcode_png(bytes: &[u8]) -> Result<Server, QrError>; // 内部复用 parse_share_link
```

**pac**

```rust
pub struct PacSettings { pub use_gfwlist: bool, pub custom_rules: Vec<String> }

pub fn build_pac(settings: &PacSettings, gfwlist: &[String]) -> String;
pub fn parse_user_rule(rule: &str) -> Result<Rule, PacError>; // DOMAIN / DOMAIN-SUFFIX / IP-CIDR
```

PAC 服务：core 内 tokio 任务，axum 提供 `GET /proxy.pac`，规则变更后热更新（内存态切换，无重启）。内置 `resources/gfwlist.txt` 快照；在线更新 GFWList 为 v1.1。

**backend（sing-box 进程管理）**

```rust
pub struct CoreManager {
    child: Option<tokio::process::Child>,
    lock: fs2::FileExt,
    restart_count: u32,
    last_restart: Instant,
}

impl CoreManager {
    pub async fn start(&mut self, cfg: &AppConfig) -> Result<(), BackendError>;
    pub async fn stop(&mut self) -> Result<(), BackendError>;
    pub async fn restart(&mut self, cfg: &AppConfig) -> Result<(), BackendError>;
    pub fn status(&self) -> BackendStatus;
}
```

崩溃策略：`wait` 循环监听退出码；30 秒内崩溃 ≥3 次则停止并上报 `TooManyRestarts`；否则退避重启（1s、2s、4s…）。

**system_proxy**

```rust
pub trait SystemProxy: Send + Sync {
    fn apply(&self, mode: &ProxyMode, proxy: &ProxySettings) -> Result<(), SystemProxyError>;
    fn clear(&self) -> Result<(), SystemProxyError>;
}

pub fn detect() -> SystemProxyKind; // MacOS | GSettings | Kde | Unsupported
pub struct Endpoints { pub mixed: SocketAddr, pub pac: SocketAddr }
```

`SystemProxyError`：`PermissionDenied`、`UnsupportedDesktop`、`CommandFailed(String)`。core 不输出 UI 文案，只返回错误码。

**logging**

```rust
pub fn init_logging(settings: &LogSettings) -> LogHandle;
pub struct LogHandle { pub ring: Arc<RwLock<VecDeque<LogEntry>>>, pub shutdown: watch::Sender<bool> }
pub struct LogEntry { pub ts: DateTime<Utc>, pub level: Level, pub target: String, pub message: String }
```

自定义 tracing layer：每条约 500 字节入内存环形缓冲（上限 2000 条），同时写入按大小轮转的文件（默认 10MB × 5）。日志脱敏在写入前执行（密码字段一律替换为 `***`）。

### 5.3 CLI 命令设计（clap）

```text
pappus run [--config <path>] [--json]
pappus servers add <type> <name> <host> <port> <password> [--cipher <c>] [--sni <s>] [--udp]
pappus servers list [--json]
pappus servers remove <id>
pappus servers update <id> [--name <n>] [--host <h>] [--port <p>] [--password <p>] [--sni <s>] [--cipher <c>]
pappus subscription add <name> <url>
pappus subscription refresh <id> [--json]
pappus subscription remove <id>
pappus mode set <global|pac|manual>
pappus config validate [--config <path>]
pappus status [--json]
```

`--json` 输出稳定 JSON（`{"ok":true,...}` / `{"ok":false,"code":"...","message":"..."}`），供脚本消费；日志输出到 stdout，`run` 支持 `--log-file`。

### 5.4 DNS 与 UDP 策略

- UDP 转发由 sing-box mixed inbound `udp: true` 提供
- DNS：sing-box `dns` 段启用，上游为公共 DNS（如 `tls://8.8.8.8/dns-query`），并让 DNS 查询走选中服务器 outbound（防泄漏）
- 具体 DNS 上游清单与路由规则在 M1 集成时用真实链路验证后锁定

## 6. GUI 设计

### 6.1 Tauri commands（Rust → 前端）

```text
get_state()                                  -> AppState (servers, mode, enabled, status, logs…)
add_server(server) / update_server / remove_server / select_server(id)
test_latency(id)
add_subscription(name,url) / refresh_subscription(id) / remove_subscription(id)
set_mode(mode) / set_proxy_enabled(bool)
get_settings() / update_settings(settings)
get_logs(filter) / clear_logs()
generate_qrcode(serverId)                    -> PNG data URL
decode_qrcode_image(path)                    -> 解析图片文件
capture_qrcode(frameBase64)                  -> 前端摄像头帧 → Rust 解码
get_i18n_messages(locale) / set_locale(locale)
```

### 6.2 前端结构

```text
apps/pappus-gui/src/
├── main.ts / App.vue
├── router.ts                 # 服务器 / 订阅 / 设置 / 日志
├── stores/                   # Pinia：appStore（状态与 IPC 封装）
├── i18n/                     # zh-CN.ts / en.ts
├── views/                    # Servers / Subscriptions / Settings / Logs
├── components/               # ServerItem / AddServerModal / QrModal / TrayMenu…
└── api.ts                    # Tauri invoke 的类型化封装
```

### 6.3 托盘与窗口行为

- 主窗口关闭 → 隐藏到托盘，不退出
- 托盘菜单：开关代理、模式子菜单、服务器切换子菜单、打开主窗口、退出
- 开机自启：macOS 写 `~/Library/LaunchAgents/io.pappus.plist`；Linux 写 `~/.config/autostart/pappus.desktop`
- 系统代理授权失败等需要用户动作的事件，通过 Tauri event 推送前端，用 i18n 文案展示

### 6.4 扫码方案

- 前端 `getUserMedia` 获取摄像头帧 → 缩放到约 640px → `capture_qrcode(frameBase64)` 传给 Rust（rxing 解码）→ 返回解析结果
- 摄像头不可用/被拒时，提供"从图片文件导入"，走 `decode_qrcode_image`
- Linux 摄像头权限问题通过浏览器权限提示与降级路径覆盖

## 7. 系统代理实现

### 7.1 macOS

- 通过 `networksetup` 修改当前活动网络服务的 HTTP/HTTPS/SOCKS 代理：
  - 全局：`-setwebproxy <svc> 127.0.0.1 <mixedPort>`、`-setsecurewebproxy`、`-setsocksfirewallproxy`，并 `-setwebproxystate <svc> on`
  - PAC：`-setautoproxyurl <svc> http://127.0.0.1:<pacPort>/proxy.pac` 并开启
- `networksetup` 修改需要管理员权限：通过 `osascript -e 'do shell script "…" with administrator privileges'` 弹系统授权框；用户拒绝 → `PermissionDenied` → 降级手动模式
- 关闭/退出：还原对应状态并 `-set…proxystate off`
- 活动网络服务名通过 `networksetup -listallnetworkservices` 与路由探测确定；后续可升级为 SystemConfiguration 框架实现（列入 v1.1 优化）

### 7.2 Linux

- GNOME：`gsettings` 写 `org.gnome.system.proxy`（`mode`、`http/host/port`、`https/host/port`、`socks/host/port`、PAC 时写 `autoconfig-url` 与 `mode=auto`）
- KDE：`kwriteconfig6 --file kioslaverc --group 'Proxy Settings' --key ...` 后通过 DBus 通知 `org.kde.KIO.Scheduler` 重载
- 其他桌面/无桌面：`UnsupportedDesktop` → 降级手动模式，提示使用 CLI

### 7.3 统一行为

- `apply(mode, endpoints)` 与 `clear()` 为纯状态变更；GUI/CLI 调用前记录"开启前系统代理快照"，关闭时用快照还原
- 所有失败返回结构化错误码，不静默

## 8. 日志设计

- 统一 tracing：core、cli、gui Rust 侧全部走同一 logger
- 内存环：最新 2000 条，UI 日志页按级别/关键字过滤
- 文件：`<config_dir>/logs/pappus.log`，按 10MB × 5 轮转（自定义 layer 实现大小轮转）
- 脱敏：写入前将 `password` 字段与分享链接中的密码段替换为 `***`
- `run --log-file` 支持 CLI 落盘

## 9. 单实例与进程管理

- 锁文件：`<config_dir>/pappus.lock`，`fs2` 独占锁
- GUI 启动或 CLI `run` 时先尝试加锁；失败则：
  - GUI：提示"已有实例运行"，可选聚焦现有窗口
  - CLI：`run` 报错退出；配置类命令仍可执行（共享配置文件的读写是原子的）
- sing-box 退出监控与退避重启见 5.2 backend

## 10. 测试方案

| 层 | 内容 | 工具 |
| --- | --- | --- |
| 单元 | 分享链接解析、PAC 生成、用户规则解析、配置读写/迁移/校验 | `cargo test` + insta 快照 |
| 单元 | sing-box 配置生成快照 | insta |
| 集成 | 本地起 sing-box 测试服务端（trojan/ss 各一），验证 TCP/HTTP/SOCKS5/UDP 端到端 | `cargo test` + 测试脚本 |
| 集成 | CLI 全命令冒烟（`--json` 输出断言） | `cargo test`（assert_cmd） |
| 平台 | macOS arm64 / Linux x86_64 双矩阵构建与运行 | GitHub Actions（远端就绪后启用） |
| 平台 | 系统代理设置/还原真机验证（macOS 授权流程手动） | 手动清单 |
| 前端 | 组件与关键流程 | Vitest + Playwright（可选） |

CI 配置在仓库推到远端后补充；本地开发以 `cargo test` + `cargo clippy` + `cargo fmt` 为门禁。

## 11. 风险与开放问题

| 项 | 说明 |
| --- | --- |
| sing-box 版本基线 | M1 实施时锁定并写入 `resources/sing-box/VERSION`；配置生成以该版本 schema 为准 |
| macOS 系统代理授权 | osascript 授权弹窗体验需真机验证；SystemConfiguration 方案列 v1.1 |
| Linux 桌面差异 | 首发 GNOME/KDE，其他桌面降级手动模式 |
| 订阅格式 | 首发文本/base64；Clash YAML 列 v1.1 |
| 摄像头扫码 | Linux 权限差异大，图片导入为必保路径 |
| DNS 策略 | M1 用真实链路验证后锁定配置 |

## 12. 里程碑与实施计划

里程碑划分与需求文档一致（M1 core+CLI → M2 GUI → M3 PAC/系统代理/托盘/i18n → M4 订阅/二维码/延迟/打包）。

技术方案确认后，按 writing-plans 流程生成逐任务的实施计划（每任务含测试、代码、提交点），先产出 M1 计划并选定执行方式（子代理驱动或本会话内执行），M2–M4 依次展开。

