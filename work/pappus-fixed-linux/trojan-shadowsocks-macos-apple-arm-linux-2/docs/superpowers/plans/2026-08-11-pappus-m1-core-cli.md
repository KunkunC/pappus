# Pappus M1（core + CLI）Implementation Plan

> **For agentic workers:** 本环境未安装 superpowers 子技能，主代理以协作子代理方式逐任务执行，并在每个任务完成后做两阶段评审（先审查 diff，再跑门禁验证）。步骤使用 `- [ ]` 跟踪。

**Goal:** 建立 Pappus 工作区：core 库（配置模型与读写、服务器 CRUD、分享链接解析、sing-box 配置生成、进程管理与锁、日志）和 CLI（run / servers / mode / config validate / status），全部带单元测试。

**Architecture:** Cargo workspace，`crates/pappus-core`（无 GUI/CLI 依赖的库）+ `crates/pappus-cli`（clap 二进制）。sing-box 作为子进程由 core 的 `CoreManager` 管理；配置为 JSON，原子写；错误用 thiserror 结构化，前端/CLI 按错误码翻译，不输出密码。

**Tech Stack:** Rust 1.87（edition 2021）、tokio（process/net/sync/time/macros）、clap 4、serde/serde_json、thiserror、tracing/tracing-subscriber、base64、url、uuid、fs2；测试用 `assert_cmd` + `predicates` + `tempfile`。

## Global Constraints

- 本机所有 cargo 命令先执行 `export RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin`（Task 1 落地 `rust-toolchain.toml` 后仍保留前缀，避免依赖 rustup 默认配置）
- 每个任务结束必须通过：`cargo fmt --check`、`cargo clippy --workspace -- -D warnings`、`cargo test --workspace`
- 不引入 Global Constraints 与任务清单之外的依赖；依赖版本在 `Cargo.lock` 锁定
- 所有错误类型用 thiserror；面向用户/脚本的错误必须可映射为稳定错误码
- 日志中禁止出现完整密码；脱敏在写入前完成
- 配置目录解析：`PAPPUS_CONFIG_DIR` 环境变量优先；macOS 默认 `$HOME/Library/Application Support/pappus`，Linux 默认 `$HOME/.config/pappus`
- 测试不得依赖真实 sing-box 二进制，一律使用临时目录里的 stub 脚本
- 每个任务完成即提交，commit message 用 conventional 格式（`feat:` / `test:` / `chore:` / `docs:`）
- 目标平台 macOS arm64 与 Linux x86_64，代码不得使用平台专有 API（测试中 `cfg(unix)` 仅用于设置可执行位）

---

## 文件结构（本计划创建/修改）

```text
Cargo.toml                          # workspace 根
rust-toolchain.toml                 # 固定 1.87.0
.gitignore
crates/pappus-core/Cargo.toml
crates/pappus-core/src/lib.rs       # pub mod config/server/share_link/backend/logging
crates/pappus-core/src/config/mod.rs
crates/pappus-core/src/config/model.rs
crates/pappus-core/src/config/store.rs
crates/pappus-core/src/server.rs
crates/pappus-core/src/share_link.rs
crates/pappus-core/src/backend/mod.rs
crates/pappus-core/src/backend/config.rs
crates/pappus-core/src/backend/manager.rs
crates/pappus-core/src/logging.rs
crates/pappus-cli/Cargo.toml
crates/pappus-cli/src/main.rs
README.md
LICENSE
CONTRIBUTING.md
.github/workflows/ci.yml
scripts/fetch-singbox.sh
```

---

### Task 1: Workspace 骨架

**Files:**
- Create: `Cargo.toml`、`rust-toolchain.toml`、`.gitignore`、`crates/pappus-core/Cargo.toml`、`crates/pappus-core/src/lib.rs`、`crates/pappus-core/tests/smoke.rs`、`crates/pappus-cli/Cargo.toml`、`crates/pappus-cli/src/main.rs`

**Interfaces:**
- Consumes: 无
- Produces: workspace 可构建；`pappus_core::version() -> &'static str`；`pappus-cli` 二进制可运行

- [ ] **Step 1: 写失败测试**

创建 `crates/pappus-core/tests/smoke.rs`：

```rust
#[test]
fn core_version_matches_package() {
    assert_eq!(pappus_core::version(), "0.1.0");
}
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test --workspace`
Expected: FAIL（找不到 `pappus-core` crate）

- [ ] **Step 3: 实现骨架**

`Cargo.toml`：

```toml
[workspace]
resolver = "2"
members = ["crates/pappus-core", "crates/pappus-cli"]

[workspace.package]
version = "0.1.0"
edition = "2021"
license = "GPL-3.0-or-later"
rust-version = "1.87"
```

`rust-toolchain.toml`：

```toml
[toolchain]
channel = "1.87.0"
```

`.gitignore`：

```gitignore
/target
**/*.rs.bk
.DS_Store
```

`crates/pappus-core/Cargo.toml`：

```toml
[package]
name = "pappus-core"
version.workspace = true
edition.workspace = true
license.workspace = true
rust-version.workspace = true
```

`crates/pappus-core/src/lib.rs`：

```rust
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
```

`crates/pappus-cli/Cargo.toml`：

```toml
[package]
name = "pappus-cli"
version.workspace = true
edition.workspace = true
license.workspace = true
rust-version.workspace = true

[dependencies]
pappus-core = { path = "../pappus-core" }
```

`crates/pappus-cli/src/main.rs`：

```rust
fn main() {
    println!("pappus {}", pappus_core::version());
}
```

- [ ] **Step 4: 门禁**

Run: `cargo test --workspace`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS；`cargo run -p pappus-cli` 输出 `pappus 0.1.0`

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "chore: bootstrap pappus workspace (core + cli)"
```

---

### Task 2: 配置模型与 ConfigStore

**Files:**
- Create: `crates/pappus-core/src/config/mod.rs`、`crates/pappus-core/src/config/model.rs`、`crates/pappus-core/src/config/store.rs`
- Modify: `crates/pappus-core/src/lib.rs`（加 `pub mod config;`）
- Modify: `crates/pappus-core/Cargo.toml`（加 serde/serde_json/thiserror）

**Interfaces:**
- Consumes: 无
- Produces: `config::model::{AppConfig, ProxyMode, ProxySettings, ServerType, Server, Subscription, PacSettings, LogSettings}`（全部 `Serialize + Deserialize + PartialEq + Clone`）、`config::store::{ConfigStore, ConfigError, validate}`、`config::config_dir() -> PathBuf`

- [ ] **Step 1: 写失败测试**

`crates/pappus-core/src/config/store.rs` 底部追加测试（`#[cfg(test)] mod tests`）：

```rust
use super::*;
use crate::config::model::AppConfig;

#[test]
fn default_ports() {
    let cfg = AppConfig::default();
    assert_eq!(cfg.proxy.mixed_port, 1080);
    assert_eq!(cfg.proxy.pac_port, 8090);
    assert_eq!(cfg.mode, crate::config::model::ProxyMode::Manual);
}

#[test]
fn roundtrip_preserves_config() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let store = ConfigStore::new(path.clone());
    let mut cfg = AppConfig::default();
    cfg.proxy.mixed_port = 1234;
    store.save(&cfg).unwrap();
    assert!(!path.with_extension("json.tmp").exists());
    assert_eq!(store.load().unwrap(), cfg);
}

#[test]
fn corrupt_config_is_backed_up_and_rebuilt() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    std::fs::write(&path, "not json {").unwrap();
    let store = ConfigStore::new(path);
    let cfg = store.load().unwrap();
    assert_eq!(cfg, AppConfig::default());
    assert!(path.with_extension("json.bak").exists());
}

#[test]
fn same_ports_rejected() {
    let mut cfg = AppConfig::default();
    cfg.proxy.pac_port = cfg.proxy.mixed_port;
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::new(dir.path().join("config.json"));
    assert!(store.save(&cfg).is_err());
}

#[test]
fn config_dir_respects_env() {
    std::env::set_var("PAPPUS_CONFIG_DIR", "/tmp/pappus-test-dir");
    assert_eq!(config_dir(), std::path::PathBuf::from("/tmp/pappus-test-dir"));
    std::env::remove_var("PAPPUS_CONFIG_DIR");
}
```

`Cargo.toml` 追加依赖（core）：

```toml
[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"

[dev-dependencies]
tempfile = "3"
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core config`
Expected: FAIL（模块/类型不存在）

- [ ] **Step 3: 实现**

`crates/pappus-core/src/config/model.rs`：

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyMode { Global, Pac, Manual }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxySettings {
    pub mixed_port: u16,
    pub pac_port: u16,
    pub listen: String,
    pub udp: bool,
}

impl Default for ProxySettings {
    fn default() -> Self {
        Self { mixed_port: 1080, pac_port: 8090, listen: "127.0.0.1".to_string(), udp: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerType { Trojan, Shadowsocks }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    #[serde(rename = "type")]
    pub type_: ServerType,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub password: String,
    pub cipher: Option<String>,
    pub sni: Option<String>,
    pub udp: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub name: String,
    pub url: String,
    pub nodes: Vec<Server>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PacSettings {
    pub use_gfwlist: bool,
    pub custom_rules: Vec<String>,
}

impl Default for PacSettings {
    fn default() -> Self { Self { use_gfwlist: true, custom_rules: Vec::new() } }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogSettings {
    pub level: String,
    pub max_size_mb: u64,
    pub max_files: u32,
}

impl Default for LogSettings {
    fn default() -> Self {
        Self { level: "info".to_string(), max_size_mb: 10, max_files: 5 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            mode: ProxyMode::Manual,
            proxy: ProxySettings::default(),
            selected_server: None,
            servers: Vec::new(),
            subscriptions: Vec::new(),
            pac: PacSettings::default(),
            logs: LogSettings::default(),
            i18n: "zh-CN".to_string(),
        }
    }
}
```

`crates/pappus-core/src/config/mod.rs`：

```rust
pub mod model;
pub mod store;

use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("PAPPUS_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    #[cfg(target_os = "macos")]
    let base = PathBuf::from(home).join("Library/Application Support");
    #[cfg(not(target_os = "macos"))]
    let base = PathBuf::from(home).join(".config");
    base.join("pappus")
}
```

`crates/pappus-core/src/config/store.rs`：

```rust
use super::model::AppConfig;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid config: {0}")]
    Invalid(String),
}

pub struct ConfigStore {
    pub path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self) -> Result<AppConfig, ConfigError> {
        if !self.path.exists() {
            return Ok(AppConfig::default());
        }
        let raw = fs::read_to_string(&self.path)?;
        let cfg: AppConfig = match serde_json::from_str(&raw) {
            Ok(c) => c,
            Err(_) => {
                let backup = self.path.with_extension("json.bak");
                let _ = fs::copy(&self.path, &backup);
                AppConfig::default()
            }
        };
        validate(&cfg)?;
        Ok(cfg)
    }

    pub fn save(&self, cfg: &AppConfig) -> Result<(), ConfigError> {
        validate(cfg)?;
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_string_pretty(cfg)?)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

pub fn validate(cfg: &AppConfig) -> Result<(), ConfigError> {
    if cfg.proxy.mixed_port == cfg.proxy.pac_port {
        return Err(ConfigError::Invalid("mixed_port and pac_port must differ".into()));
    }
    if cfg.proxy.listen.parse::<std::net::IpAddr>().is_err() {
        return Err(ConfigError::Invalid("listen must be a valid IP address".into()));
    }
    Ok(())
}
```

修改 `crates/pappus-core/src/lib.rs`：

```rust
pub mod config;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
```

- [ ] **Step 4: 门禁**

Run: `cargo test -p pappus-core`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): config model and atomic ConfigStore"
```

---

### Task 3: 服务器 CRUD 与延迟测试

**Files:**
- Create: `crates/pappus-core/src/server.rs`
- Modify: `crates/pappus-core/src/lib.rs`（加 `pub mod server;`）
- Modify: `crates/pappus-core/Cargo.toml`（加 uuid、tokio）

**Interfaces:**
- Consumes: `config::model::{AppConfig, Server, ServerType}`
- Produces: `server::{ServerError, validate_server, add_server, update_server, remove_server, select_server, selected_server, LatencyError, test_latency}`

- [ ] **Step 1: 写失败测试**

`crates/pappus-core/src/server.rs` 底部追加：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::{AppConfig, Server, ServerType};

    fn sample() -> Server {
        Server {
            id: String::new(),
            type_: ServerType::Trojan,
            name: "test".into(),
            host: "example.com".into(),
            port: 443,
            password: "pw".into(),
            cipher: None,
            sni: None,
            udp: true,
        }
    }

    #[test]
    fn add_assigns_uuid_and_selects() {
        let mut cfg = AppConfig::default();
        let s = add_server(&mut cfg, sample()).unwrap();
        assert!(!s.id.is_empty());
        select_server(&mut cfg, &s.id).unwrap();
        assert_eq!(selected_server(&cfg).unwrap().id, s.id);
    }

    #[test]
    fn update_and_remove() {
        let mut cfg = AppConfig::default();
        let s = add_server(&mut cfg, sample()).unwrap();
        let mut edited = s.clone();
        edited.name = "renamed".into();
        update_server(&mut cfg, edited.clone()).unwrap();
        assert_eq!(cfg.servers[0].name, "renamed");
        remove_server(&mut cfg, &edited.id).unwrap();
        assert!(cfg.servers.is_empty());
        assert!(cfg.selected_server.is_none());
    }

    #[test]
    fn validate_rejects_blank_and_missing_cipher() {
        let mut bad = sample();
        bad.name = "  ".into();
        assert!(matches!(validate_server(&bad), Err(ServerError::Invalid(_))));
        bad.name = "ok".into();
        bad.type_ = ServerType::Shadowsocks;
        assert!(matches!(validate_server(&bad), Err(ServerError::Invalid(_))));
        bad.cipher = Some("aes-256-gcm".into());
        assert!(validate_server(&bad).is_ok());
    }

    #[tokio::test]
    async fn latency_ok_against_local_listener() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            loop {
                let (mut sock, _) = listener.accept().await.unwrap();
                let _ = tokio::io::AsyncReadExt::read(&mut sock, &mut [0u8; 1]).await;
            }
        });
        let d = test_latency("127.0.0.1", addr.port(), std::time::Duration::from_secs(2)).await;
        assert!(d.is_ok());
        handle.abort();
    }
}
```

`Cargo.toml` 追加依赖（core）：

```toml
uuid = { version = "1", features = ["v4"] }
tokio = { version = "1", features = ["rt-multi-thread", "macros", "net", "time", "io-util"] }
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core server`
Expected: FAIL（模块不存在）

- [ ] **Step 3: 实现**

`crates/pappus-core/src/server.rs`：

```rust
use crate::config::model::{AppConfig, Server, ServerType};
use std::time::Duration;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("server not found: {0}")]
    NotFound(String),
    #[error("invalid server: {0}")]
    Invalid(String),
}

pub fn validate_server(s: &Server) -> Result<(), ServerError> {
    if s.name.trim().is_empty() {
        return Err(ServerError::Invalid("name is required".into()));
    }
    if s.host.trim().is_empty() {
        return Err(ServerError::Invalid("host is required".into()));
    }
    if s.port == 0 {
        return Err(ServerError::Invalid("port must be 1..=65535".into()));
    }
    if s.password.is_empty() {
        return Err(ServerError::Invalid("password is required".into()));
    }
    if s.type_ == ServerType::Shadowsocks && s.cipher.as_deref().unwrap_or("").is_empty() {
        return Err(ServerError::Invalid("cipher is required for shadowsocks".into()));
    }
    Ok(())
}

pub fn add_server(cfg: &mut AppConfig, mut s: Server) -> Result<Server, ServerError> {
    validate_server(&s)?;
    if s.id.is_empty() {
        s.id = Uuid::new_v4().to_string();
    }
    cfg.servers.push(s.clone());
    Ok(s)
}

pub fn update_server(cfg: &mut AppConfig, s: Server) -> Result<(), ServerError> {
    validate_server(&s)?;
    let idx = cfg
        .servers
        .iter()
        .position(|x| x.id == s.id)
        .ok_or_else(|| ServerError::NotFound(s.id.clone()))?;
    cfg.servers[idx] = s;
    Ok(())
}

pub fn remove_server(cfg: &mut AppConfig, id: &str) -> Result<(), ServerError> {
    let idx = cfg
        .servers
        .iter()
        .position(|x| x.id == id)
        .ok_or_else(|| ServerError::NotFound(id.to_string()))?;
    cfg.servers.remove(idx);
    if cfg.selected_server.as_deref() == Some(id) {
        cfg.selected_server = None;
    }
    Ok(())
}

pub fn select_server(cfg: &mut AppConfig, id: &str) -> Result<(), ServerError> {
    if !cfg.servers.iter().any(|x| x.id == id) {
        return Err(ServerError::NotFound(id.to_string()));
    }
    cfg.selected_server = Some(id.to_string());
    Ok(())
}

pub fn selected_server(cfg: &AppConfig) -> Option<&Server> {
    cfg.selected_server
        .as_ref()
        .and_then(|id| cfg.servers.iter().find(|s| &s.id == id))
}

#[derive(Debug, Error)]
pub enum LatencyError {
    #[error("connect failed: {0}")]
    Connect(String),
    #[error("timeout")]
    Timeout,
}

pub async fn test_latency(
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<Duration, LatencyError> {
    let start = std::time::Instant::now();
    let fut = tokio::net::TcpStream::connect((host, port));
    match tokio::time::timeout(timeout, fut).await {
        Ok(Ok(_)) => Ok(start.elapsed()),
        Ok(Err(e)) => Err(LatencyError::Connect(e.to_string())),
        Err(_) => Err(LatencyError::Timeout),
    }
}
```

修改 `crates/pappus-core/src/lib.rs`：加 `pub mod server;`

- [ ] **Step 4: 门禁**

Run: `cargo test -p pappus-core`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): server CRUD and TCP latency test"
```

---

### Task 4: 分享链接解析与生成

**Files:**
- Create: `crates/pappus-core/src/share_link.rs`
- Modify: `crates/pappus-core/src/lib.rs`（加 `pub mod share_link;`）
- Modify: `crates/pappus-core/Cargo.toml`（加 base64、url）

**Interfaces:**
- Consumes: `config::model::{Server, ServerType}`
- Produces: `share_link::{ShareLinkError, parse_share_link, generate_share_link}`

- [ ] **Step 1: 写失败测试**

`crates/pappus-core/src/share_link.rs` 底部追加：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::ServerType;

    #[test]
    fn parse_ss_sip002() {
        let s = parse_share_link("ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#node").unwrap();
        assert_eq!(s.type_, ServerType::Shadowsocks);
        assert_eq!(s.host, "1.2.3.4");
        assert_eq!(s.port, 8388);
        assert_eq!(s.cipher.as_deref(), Some("aes-256-gcm"));
        assert_eq!(s.password, "pwd");
        assert_eq!(s.name, "node");
    }

    #[test]
    fn parse_ss_legacy() {
        // base64("aes-256-gcm:pwd@1.2.3.4:8388")
        let s = parse_share_link("ss://YWVzLTI1Ni1nY206cHdkQDEuMi4zLjQ6ODM4OA==").unwrap();
        assert_eq!(s.cipher.as_deref(), Some("aes-256-gcm"));
        assert_eq!(s.host, "1.2.3.4");
    }

    #[test]
    fn parse_trojan_with_sni() {
        let s = parse_share_link("trojan://pass%40word@example.com:443?sni=cdn.example.com#my").unwrap();
        assert_eq!(s.type_, ServerType::Trojan);
        assert_eq!(s.host, "example.com");
        assert_eq!(s.password, "pass@word");
        assert_eq!(s.sni.as_deref(), Some("cdn.example.com"));
        assert_eq!(s.name, "my");
    }

    #[test]
    fn roundtrip_ss() {
        let s = parse_share_link("ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#node").unwrap();
        let link = generate_share_link(&s).unwrap();
        let s2 = parse_share_link(&link).unwrap();
        assert_eq!(s.cipher, s2.cipher);
        assert_eq!(s.host, s2.host);
        assert_eq!(s.port, s2.port);
        assert_eq!(s.password, s2.password);
    }

    #[test]
    fn errors() {
        assert!(matches!(
            parse_share_link("vless://x@y:1"),
            Err(ShareLinkError::UnsupportedScheme(_))
        ));
        assert!(matches!(
            parse_share_link("ss://not-base64@1.2.3.4:1"),
            Err(ShareLinkError::InvalidBase64)
        ));
    }
}
```

`Cargo.toml` 追加依赖（core）：

```toml
base64 = "0.22"
url = "2"
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core share_link`
Expected: FAIL（模块不存在）

- [ ] **Step 3: 实现**

`crates/pappus-core/src/share_link.rs`：

```rust
use crate::config::model::{Server, ServerType};
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use thiserror::Error;
use url::Url;

#[derive(Debug, Error)]
pub enum ShareLinkError {
    #[error("unsupported scheme: {0}")]
    UnsupportedScheme(String),
    #[error("missing field: {0}")]
    MissingField(&'static str),
    #[error("invalid base64 payload")]
    InvalidBase64,
    #[error("invalid url: {0}")]
    InvalidUrl(String),
}

pub fn parse_share_link(input: &str) -> Result<Server, ShareLinkError> {
    let input = input.trim();
    if let Some(rest) = input.strip_prefix("ss://") {
        parse_ss(rest)
    } else if let Some(rest) = input.strip_prefix("trojan://") {
        parse_trojan(rest)
    } else {
        let scheme = input.split(':').next().unwrap_or("");
        Err(ShareLinkError::UnsupportedScheme(scheme.to_string()))
    }
}

fn decode_userinfo(userinfo: &str) -> Result<String, ShareLinkError> {
    URL_SAFE_NO_PAD
        .decode(userinfo)
        .or_else(|_| STANDARD.decode(userinfo))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|_| ShareLinkError::InvalidBase64)
}

fn finish_ss(userinfo: &str, hostport: &str, fragment: &str) -> Result<Server, ShareLinkError> {
    let decoded = decode_userinfo(userinfo)?;
    let (method, password) = decoded
        .split_once(':')
        .ok_or(ShareLinkError::MissingField("method:password"))?;
    let (host, port) = hostport
        .rsplit_once(':')
        .ok_or(ShareLinkError::MissingField("port"))?;
    Ok(Server {
        id: String::new(),
        type_: ServerType::Shadowsocks,
        name: fragment.to_string(),
        host: host.to_string(),
        port: port.parse().map_err(|_| ShareLinkError::MissingField("port"))?,
        password: password.to_string(),
        cipher: Some(method.to_string()),
        sni: None,
        udp: true,
    })
}

fn parse_ss(rest: &str) -> Result<Server, ShareLinkError> {
    match rest.split_once('@') {
        Some((userinfo, rest2)) => {
            let (hostport, fragment) = rest2.split_once('#').unwrap_or((rest2, ""));
            finish_ss(userinfo, hostport, fragment)
        }
        None => {
            // legacy: 整个 payload 是 base64("method:password@host:port")
            let decoded = decode_userinfo(rest)?;
            let (userinfo, hostport) = decoded
                .split_once('@')
                .ok_or(ShareLinkError::MissingField("userinfo"))?;
            finish_ss(userinfo, hostport, "")
        }
    }
}

fn parse_trojan(rest: &str) -> Result<Server, ShareLinkError> {
    let url = Url::parse(&format!("trojan://{rest}"))
        .map_err(|e| ShareLinkError::InvalidUrl(e.to_string()))?;
    let password = url
        .password()
        .ok_or(ShareLinkError::MissingField("password"))?
        .to_string();
    let host = url
        .host_str()
        .ok_or(ShareLinkError::MissingField("host"))?
        .to_string();
    let port = url.port().unwrap_or(443);
    let sni = url
        .query_pairs()
        .find(|(k, _)| k == "sni")
        .map(|(_, v)| v.into_owned());
    let name = url.fragment().unwrap_or("").to_string();
    Ok(Server {
        id: String::new(),
        type_: ServerType::Trojan,
        name,
        host,
        port,
        password,
        cipher: None,
        sni: Some(sni.unwrap_or_else(|| host.clone())),
        udp: true,
    })
}

pub fn generate_share_link(s: &Server) -> Result<String, ShareLinkError> {
    match s.type_ {
        ServerType::Shadowsocks => {
            let cipher = s.cipher.as_deref().ok_or(ShareLinkError::MissingField("cipher"))?;
            let userinfo = URL_SAFE_NO_PAD.encode(format!("{cipher}:{}", s.password));
            Ok(format!("ss://{userinfo}@{}:{}#{}", s.host, s.port, s.name))
        }
        ServerType::Trojan => {
            let mut url = Url::parse(&format!("trojan://{}@{}:{}", s.password, s.host, s.port))
                .map_err(|e| ShareLinkError::InvalidUrl(e.to_string()))?;
            url.set_fragment(Some(&s.name));
            if let Some(sni) = &s.sni {
                url.query_pairs_mut().append_pair("sni", sni);
            }
            Ok(url.to_string())
        }
    }
}
```

修改 `crates/pappus-core/src/lib.rs`：加 `pub mod share_link;`

- [ ] **Step 4: 门禁**

Run: `cargo test -p pappus-core`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): ss/trojan share link parse and generate"
```

---

### Task 5: sing-box 配置生成

**Files:**
- Create: `crates/pappus-core/src/backend/mod.rs`、`crates/pappus-core/src/backend/config.rs`
- Modify: `crates/pappus-core/src/lib.rs`（加 `pub mod backend;`）

**Interfaces:**
- Consumes: `config::model::{AppConfig, ServerType}`
- Produces: `backend::config::{BackendError, build_singbox_config}`；`backend::manager`（Task 6）

- [ ] **Step 1: 写失败测试**

`crates/pappus-core/src/backend/config.rs` 底部追加：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::{AppConfig, Server, ServerType};

    fn cfg_with(server: Server) -> AppConfig {
        let mut cfg = AppConfig::default();
        let id = server.id.clone();
        cfg.servers.push(server);
        cfg.selected_server = Some(id);
        cfg
    }

    fn trojan() -> Server {
        Server {
            id: "abc".into(),
            type_: ServerType::Trojan,
            name: "t".into(),
            host: "example.com".into(),
            port: 443,
            password: "pw".into(),
            cipher: None,
            sni: Some("cdn.example.com".into()),
            udp: true,
        }
    }

    #[test]
    fn trojan_outbound() {
        let cfg = cfg_with(trojan());
        let v = build_singbox_config(&cfg).unwrap();
        assert_eq!(v["outbounds"][0]["type"], "trojan");
        assert_eq!(v["outbounds"][0]["tls"]["server_name"], "cdn.example.com");
        assert_eq!(v["inbounds"][0]["listen_port"], 1080);
        assert_eq!(v["route"]["final"], "server-abc");
    }

    #[test]
    fn sni_falls_back_to_host() {
        let mut s = trojan();
        s.sni = None;
        let v = build_singbox_config(&cfg_with(s)).unwrap();
        assert_eq!(v["outbounds"][0]["tls"]["server_name"], "example.com");
    }

    #[test]
    fn ss_outbound() {
        let mut s = trojan();
        s.type_ = ServerType::Shadowsocks;
        s.cipher = Some("aes-256-gcm".into());
        let v = build_singbox_config(&cfg_with(s)).unwrap();
        assert_eq!(v["outbounds"][0]["type"], "shadowsocks");
        assert_eq!(v["outbounds"][0]["method"], "aes-256-gcm");
    }

    #[test]
    fn no_selected_server_errors() {
        assert!(matches!(
            build_singbox_config(&AppConfig::default()),
            Err(BackendError::NoServerSelected)
        ));
    }
}
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core backend`
Expected: FAIL（模块不存在）

- [ ] **Step 3: 实现**

`crates/pappus-core/src/backend/mod.rs`：

```rust
pub mod config;
pub mod manager;
```

`crates/pappus-core/src/backend/config.rs`：

```rust
use crate::config::model::{AppConfig, ServerType};
use serde_json::{json, Value};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BackendError {
    #[error("no server selected")]
    NoServerSelected,
    #[error("invalid server: {0}")]
    Invalid(String),
}

pub fn build_singbox_config(cfg: &AppConfig) -> Result<Value, BackendError> {
    let server = cfg
        .servers
        .iter()
        .find(|s| Some(&s.id) == cfg.selected_server.as_ref())
        .ok_or(BackendError::NoServerSelected)?;
    let tag = format!("server-{}", server.id);
    let outbound = match server.type_ {
        ServerType::Trojan => json!({
            "type": "trojan",
            "tag": tag,
            "server": server.host,
            "server_port": server.port,
            "password": server.password,
            "tls": {
                "enabled": true,
                "server_name": server.sni.clone().unwrap_or_else(|| server.host.clone()),
                "alpn": ["h2", "http/1.1"]
            }
        }),
        ServerType::Shadowsocks => json!({
            "type": "shadowsocks",
            "tag": tag,
            "server": server.host,
            "server_port": server.port,
            "method": server
                .cipher
                .clone()
                .ok_or_else(|| BackendError::Invalid("cipher missing".into()))?,
            "password": server.password
        }),
    };
    Ok(json!({
        "log": { "level": cfg.logs.level },
        "inbounds": [{
            "type": "mixed",
            "tag": "mixed-in",
            "listen": cfg.proxy.listen,
            "listen_port": cfg.proxy.mixed_port,
            "udp": cfg.proxy.udp
        }],
        "outbounds": [outbound],
        "route": { "final": format!("server-{}", server.id) },
        "dns": {
            "servers": [{
                "tag": "remote",
                "address": "tls://8.8.8.8/dns-query",
                "detour": format!("server-{}", server.id)
            }]
        }
    }))
}
```

修改 `crates/pappus-core/src/lib.rs`：加 `pub mod backend;`

- [ ] **Step 4: 门禁**

Run: `cargo test -p pappus-core`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): sing-box config generation"
```

---

### Task 6: CoreManager（锁、子进程、退避重启）

**Files:**
- Create: `crates/pappus-core/src/backend/manager.rs`
- Modify: `crates/pappus-core/Cargo.toml`（加 fs2）

**Interfaces:**
- Consumes: 无直接依赖（使用 serde_json::Value）
- Produces: `backend::manager::{ProcessError, CoreManager}`（`new`、`acquire_lock`、`is_running`、`start`、`stop`、`run_supervised`）

- [ ] **Step 1: 写失败测试**

`crates/pappus-core/src/backend/manager.rs` 底部追加：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    use tokio::sync::watch;

    fn stub(code: i32) -> std::path::PathBuf {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("stub");
        std::fs::write(&p, format!("#!/bin/sh\nexit {code}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    #[tokio::test]
    async fn lock_is_exclusive() {
        let dir = tempfile::tempdir().unwrap();
        let lock_path = dir.path().join("pappus.lock");
        let mut m1 = CoreManager::new();
        let mut m2 = CoreManager::new();
        m1.acquire_lock(&lock_path).unwrap();
        assert!(matches!(m2.acquire_lock(&lock_path), Err(ProcessError::LockHeld)));
    }

    #[tokio::test]
    async fn start_and_stop() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = CoreManager::new();
        m.acquire_lock(&dir.path().join("pappus.lock")).unwrap();
        m.start(&stub(0), &json!({"x": 1})).await.unwrap();
        assert!(m.is_running());
        m.stop().await.unwrap();
        assert!(!m.is_running());
    }

    #[tokio::test]
    async fn nonzero_exit_reported() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = CoreManager::new();
        m.acquire_lock(&dir.path().join("pappus.lock")).unwrap();
        let (_tx, rx) = watch::channel(false);
        let err = m.run_supervised(&stub(1), &json!({"x": 1}), rx).await;
        assert!(matches!(err, Err(ProcessError::ChildExited(1))));
    }

    #[tokio::test]
    async fn too_many_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = CoreManager::new();
        m.acquire_lock(&dir.path().join("pappus.lock")).unwrap();
        let (_tx, rx) = watch::channel(false);
        let err = m.run_supervised(&stub(0), &json!({"x": 1}), rx).await;
        assert!(matches!(err, Err(ProcessError::TooManyRestarts)));
    }
}
```

`Cargo.toml` 追加依赖（core）：

```toml
fs2 = "0.4"
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core backend::manager`
Expected: FAIL（模块不存在）

- [ ] **Step 3: 实现**

`crates/pappus-core/src/backend/manager.rs`：

```rust
use fs2::FileExt;
use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::process::{Child, Command};
use tokio::sync::watch;

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("backend already running")]
    AlreadyRunning,
    #[error("lock held by another instance")]
    LockHeld,
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("too many restarts")]
    TooManyRestarts,
    #[error("child exited with code {0}")]
    ChildExited(i32),
}

pub struct CoreManager {
    child: Option<Child>,
    lock: Option<File>,
    restarts: Vec<Instant>,
    max_restarts: u32,
    window: Duration,
}

impl CoreManager {
    pub fn new() -> Self {
        Self {
            child: None,
            lock: None,
            restarts: Vec::new(),
            max_restarts: 3,
            window: Duration::from_secs(30),
        }
    }

    pub fn acquire_lock(&mut self, lock_path: &Path) -> Result<(), ProcessError> {
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(lock_path)?;
        file.try_lock_exclusive().map_err(|_| ProcessError::LockHeld)?;
        self.lock = Some(file);
        Ok(())
    }

    pub fn is_running(&self) -> bool {
        self.child.is_some()
    }

    fn temp_config_path() -> PathBuf {
        std::env::temp_dir().join("pappus-singbox.json")
    }

    pub async fn start(&mut self, bin: &Path, config: &Value) -> Result<(), ProcessError> {
        if self.child.is_some() {
            return Err(ProcessError::AlreadyRunning);
        }
        let cfg_path = Self::temp_config_path();
        std::fs::write(&cfg_path, serde_json::to_vec(config)?)?;
        let child = Command::new(bin)
            .arg("run")
            .arg("-c")
            .arg(&cfg_path)
            .kill_on_drop(true)
            .spawn()?;
        self.child = Some(child);
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<(), ProcessError> {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
        Ok(())
    }

    pub async fn run_supervised(
        &mut self,
        bin: &Path,
        config: &Value,
        mut stop: watch::Receiver<bool>,
    ) -> Result<(), ProcessError> {
        loop {
            if *stop.borrow() {
                self.stop().await?;
                return Ok(());
            }
            self.start(bin, config).await?;
            let exit = tokio::select! {
                _ = stop.changed() => {
                    self.stop().await?;
                    return Ok(());
                }
                status = self.child.as_mut().expect("child just started").wait() => status,
            };
            self.child = None;
            let code = exit.map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
            if *stop.borrow() {
                return Ok(());
            }
            if code != 0 {
                return Err(ProcessError::ChildExited(code));
            }
            self.restarts.push(Instant::now());
            self.restarts.retain(|t| t.elapsed() < self.window);
            if self.restarts.len() as u32 > self.max_restarts {
                return Err(ProcessError::TooManyRestarts);
            }
            tokio::time::sleep(Duration::from_secs(1 << (self.restarts.len() - 1))).await;
        }
    }
}
```

> 行为说明：子进程以非 0 退出（如 sing-box 配置错误）直接返回 `ChildExited`；以 0 退出视为异常退出，进入退避重启，30 秒内超过 3 次返回 `TooManyRestarts`。`stop` 置 `true` 时正常停止并返回 `Ok`。

- [ ] **Step 4: 门禁**

Run: `cargo test -p pappus-core`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): sing-box process manager with lock and restart backoff"
```

---

### Task 7: 日志（内存环 + 文件轮转 + 脱敏）

**Files:**
- Create: `crates/pappus-core/src/logging.rs`
- Modify: `crates/pappus-core/src/lib.rs`（加 `pub mod logging;`）
- Modify: `crates/pappus-core/Cargo.toml`（加 tracing、tracing-subscriber）

**Interfaces:**
- Consumes: `config::model::LogSettings`
- Produces: `logging::{LogHandle, init_logging, redact}`；`LogHandle { ring: Arc<RwLock<VecDeque<String>>>, dir: PathBuf }`

- [ ] **Step 1: 写失败测试**

`crates/pappus-core/src/logging.rs` 底部追加：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn redact_json_password() {
        let out = redact(r#"{"password":"secret123"}"#);
        assert!(!out.contains("secret123"));
        assert!(out.contains("***"));
    }

    #[test]
    fn redact_share_link() {
        let out = redact("trojan://secret123@example.com:443");
        assert!(!out.contains("secret123"));
        assert!(out.contains("***"));
    }

    #[test]
    fn file_writer_rotates() {
        let dir = tempfile::tempdir().unwrap();
        let mut w = FileWriter::new(dir.path(), 100, 3);
        let blob = vec![b'x'; 40];
        for _ in 0..6 {
            w.write_all(&blob).unwrap();
        }
        assert!(dir.path().join("pappus.log.1").exists());
    }

    #[test]
    fn ring_has_capacity() {
        let ring = Arc::new(std::sync::RwLock::new(VecDeque::new()));
        let mut w = RingWriter { ring: ring.clone(), capacity: 2000 };
        for i in 0..2100u32 {
            w.write_all(format!("line {i}\n").as_bytes()).unwrap();
        }
        assert_eq!(ring.read().unwrap().len(), 2000);
    }
}
```

`Cargo.toml` 追加依赖（core）：

```toml
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core logging`
Expected: FAIL（模块不存在）

- [ ] **Step 3: 实现**

`crates/pappus-core/src/logging.rs`：

```rust
use crate::config::model::LogSettings;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

pub const RING_CAPACITY: usize = 2000;

#[derive(Clone)]
pub struct LogHandle {
    pub ring: Arc<RwLock<VecDeque<String>>>,
    pub dir: PathBuf,
}

pub fn redact(input: &str) -> String {
    let mut out = input.to_string();
    let mut start = 0;
    while let Some(pos) = out[start..].find("\"password\":\"") {
        let s = start + pos + "\"password\":\"".len();
        if let Some(e) = out[s..].find('"') {
            out.replace_range(s..s + e, "***");
            start = s + 3;
        } else {
            break;
        }
    }
    let mut idx = 0;
    while let Some(scheme_end) = out[idx..].find("://") {
        let s = idx + scheme_end + 3;
        if let Some(at) = out[s..].find('@') {
            let e = s + at;
            out.replace_range(s..e, "***");
            idx = e + 3;
        } else {
            idx = s;
        }
    }
    out
}

pub struct FileWriter {
    dir: PathBuf,
    current: PathBuf,
    max_size: u64,
    max_files: u32,
    size: u64,
    file: File,
}

impl FileWriter {
    pub fn new(dir: &Path, max_size: u64, max_files: u32) -> Self {
        std::fs::create_dir_all(dir).ok();
        let current = dir.join("pappus.log");
        let file = OpenOptions::new().create(true).append(true).open(&current).unwrap();
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        Self { dir: dir.to_path_buf(), current, max_size, max_files, size, file }
    }

    fn shifted(&self, n: u32) -> PathBuf {
        PathBuf::from(format!("{}.{}", self.current.display(), n))
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file.flush()?;
        for i in (1..self.max_files).rev() {
            let from = self.shifted(i);
            if from.exists() {
                let _ = std::fs::rename(&from, self.shifted(i + 1));
            }
        }
        let _ = std::fs::rename(&self.current, self.shifted(1));
        self.file = OpenOptions::new().create(true).append(true).open(&self.current)?;
        self.size = 0;
        Ok(())
    }
}

impl Write for FileWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.size += buf.len() as u64;
        if self.size > self.max_size {
            self.rotate()?;
        }
        self.file.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

pub struct RingWriter {
    pub ring: Arc<RwLock<VecDeque<String>>>,
    pub capacity: usize,
}

impl Write for RingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let line = String::from_utf8_lossy(buf).into_owned();
        let mut ring = self.ring.write().map_err(|_| io::Error::other("ring poisoned"))?;
        if ring.len() >= self.capacity {
            ring.pop_front();
        }
        ring.push_back(line);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Clone)]
struct MultiWriter {
    ring: RingWriter,
    file: Arc<Mutex<FileWriter>>,
}

impl Write for MultiWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let clean = redact(&String::from_utf8_lossy(buf));
        self.ring.write(clean.as_bytes())?;
        self.file
            .lock()
            .map_err(|_| io::Error::other("file lock poisoned"))?
            .write(clean.as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.ring.flush()?;
        self.file
            .lock()
            .map_err(|_| io::Error::other("file lock poisoned"))?
            .flush()
    }
}

pub fn init_logging(settings: &LogSettings, dir: &Path) -> LogHandle {
    use tracing_subscriber::EnvFilter;
    let ring = Arc::new(RwLock::new(VecDeque::new()));
    let file = Arc::new(Mutex::new(FileWriter::new(
        dir,
        settings.max_size_mb * 1024 * 1024,
        settings.max_files,
    )));
    let writer = MultiWriter {
        ring: RingWriter { ring: ring.clone(), capacity: RING_CAPACITY },
        file,
    };
    let filter = EnvFilter::new(settings.level.clone());
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(move || writer.clone())
        .init();
    LogHandle { ring, dir: dir.to_path_buf() }
}
```

修改 `crates/pappus-core/src/lib.rs`：加 `pub mod logging;`

> 说明：`io::Error::other` 为 Rust 1.74+ 稳定 API，工具链 1.87 可用。`init_logging` 每个测试进程只能调用一次，轮转/环测试直接构造 `FileWriter`/`RingWriter`。

- [ ] **Step 4: 门禁**

Run: `cargo test -p pappus-core`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): logging with ring buffer, file rotation and redaction"
```

---

### Task 8: CLI 命令

**Files:**
- Modify: `crates/pappus-cli/src/main.rs`（完整 CLI）
- Modify: `crates/pappus-cli/Cargo.toml`（加 clap；dev-deps assert_cmd、predicates、tempfile）
- Modify: `crates/pappus-core/src/config/mod.rs`（补充 `config_path()`、`lock_path()`）

**Interfaces:**
- Consumes: core 全部模块（`config`、`server`、`backend::config`、`backend::manager`）
- Produces: `pappus` 二进制子命令：`run`、`servers add/list/remove/update`、`mode set`、`config validate`、`status`；`--json` 输出稳定结构 `{"ok":bool,"data":...|"code":...,"message":...}`

- [ ] **Step 1: 写失败测试**

`crates/pappus-cli/tests/cli.rs`：

```rust
use assert_cmd::Command;
use predicates::prelude::*;
use std::path::Path;

fn bin(dir: &Path) -> Command {
    let mut cmd = Command::cargo_bin("pappus-cli").unwrap();
    cmd.env("PAPPUS_CONFIG_DIR", dir);
    cmd
}

#[test]
fn servers_crud_and_mode() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path()).args([
        "servers", "add", "trojan", "demo", "example.com", "443", "pw",
        "--sni", "cdn.example.com",
    ])
    .assert()
    .success();
    bin(dir.path()).args(["servers", "list", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("demo"));
    bin(dir.path()).args(["mode", "set", "pac"]).assert().success();
    bin(dir.path()).args(["config", "validate"]).assert().success();
    bin(dir.path()).args(["status", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"running\": false"));
}

#[test]
fn run_with_missing_binary_fails() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path())
        .args(["servers", "add", "trojan", "demo", "example.com", "443", "pw"])
        .assert()
        .success();
    bin(dir.path())
        .args(["run", "--singbox-bin", "/nonexistent/sing-box"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("No such file"));
}
```

`crates/pappus-cli/Cargo.toml` 追加：

```toml
[dependencies]
clap = { version = "4", features = ["derive"] }

[dev-dependencies]
assert_cmd = "2"
predicates = "3"
tempfile = "3"
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-cli`
Expected: FAIL（当前 main.rs 只是 hello，子命令不存在）

- [ ] **Step 3: 实现**

先补 `crates/pappus-core/src/config/mod.rs`：

```rust
pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn lock_path() -> PathBuf {
    config_dir().join("pappus.lock")
}
```

`crates/pappus-cli/src/main.rs`：

```rust
use clap::{Parser, Subcommand, ValueEnum};
use pappus_core::backend::config::build_singbox_config;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::model::{ProxyMode, Server, ServerType};
use pappus_core::config::store::ConfigStore;
use pappus_core::config::{config_path, lock_path};
use pappus_core::server::{add_server, remove_server, update_server};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::sync::watch;

#[derive(Parser)]
#[command(name = "pappus", version, about = "Lightweight Trojan/Shadowsocks proxy client")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Run {
        #[arg(long)]
        singbox_bin: PathBuf,
    },
    Servers {
        #[command(subcommand)]
        cmd: ServersCmd,
    },
    Mode {
        #[command(subcommand)]
        cmd: ModeCmd,
    },
    Config {
        #[command(subcommand)]
        cmd: ConfigCmd,
    },
    Status {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum ServersCmd {
    Add {
        #[arg(value_enum)]
        type_: TypeArg,
        name: String,
        host: String,
        port: u16,
        password: String,
        #[arg(long)]
        cipher: Option<String>,
        #[arg(long)]
        sni: Option<String>,
        #[arg(long, default_value_t = true)]
        udp: bool,
    },
    List {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    Remove {
        id: String,
    },
    Update {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        password: Option<String>,
        #[arg(long)]
        cipher: Option<String>,
        #[arg(long)]
        sni: Option<String>,
        #[arg(long)]
        udp: Option<bool>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum TypeArg { Trojan, Shadowsocks }

impl From<TypeArg> for ServerType {
    fn from(t: TypeArg) -> Self {
        match t {
            TypeArg::Trojan => ServerType::Trojan,
            TypeArg::Shadowsocks => ServerType::Shadowsocks,
        }
    }
}

#[derive(Subcommand)]
enum ModeCmd {
    Set { mode: ModeArg },
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg { Global, Pac, Manual }

impl From<ModeArg> for ProxyMode {
    fn from(m: ModeArg) -> Self {
        match m {
            ModeArg::Global => ProxyMode::Global,
            ModeArg::Pac => ProxyMode::Pac,
            ModeArg::Manual => ProxyMode::Manual,
        }
    }
}

#[derive(Subcommand)]
enum ConfigCmd {
    Validate,
}

#[derive(Serialize)]
struct CliResult {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

fn ok(data: Value) -> CliResult {
    CliResult { ok: true, data: Some(data), code: None, message: None }
}

fn fail(code: &str, message: String) -> CliResult {
    CliResult { ok: false, data: None, code: Some(code.to_string()), message: Some(message) }
}

fn print_result(r: CliResult) {
    println!("{}", serde_json::to_string_pretty(&r).unwrap());
    if !r.ok {
        std::process::exit(1);
    }
}

fn load() -> Result<(ConfigStore, pappus_core::config::model::AppConfig), pappus_core::config::store::ConfigError> {
    let store = ConfigStore::new(config_path());
    let cfg = store.load()?;
    Ok((store, cfg))
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Commands::Status { json } => {
            let _ = json;
            status_cmd()
        }
        Commands::Mode { cmd: ModeCmd::Set { mode } } => mode_cmd(mode.into()),
        Commands::Config { cmd: ConfigCmd::Validate } => validate_cmd(),
        Commands::Servers { cmd } => servers_cmd(cmd),
        Commands::Run { singbox_bin } => run_cmd(singbox_bin),
    };
    print_result(result);
}

fn status_cmd() -> CliResult {
    let (_, cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    let running = {
        let mut m = CoreManager::new();
        m.acquire_lock(&lock_path()).is_err()
    };
    ok(json!({
        "running": running,
        "mode": cfg.mode,
        "selected_server": cfg.selected_server,
    }))
}

fn mode_cmd(mode: ProxyMode) -> CliResult {
    let (store, mut cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    cfg.mode = mode;
    if let Err(e) = store.save(&cfg) {
        return fail("config", e.to_string());
    }
    ok(json!({ "mode": cfg.mode }))
}

fn validate_cmd() -> CliResult {
    match load() {
        Ok((_, cfg)) => ok(json!({ "valid": true, "servers": cfg.servers.len() })),
        Err(e) => fail("config", e.to_string()),
    }
}

fn servers_cmd(cmd: ServersCmd) -> CliResult {
    let (store, mut cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    match cmd {
        ServersCmd::Add { type_, name, host, port, password, cipher, sni, udp } => {
            let server = Server {
                id: String::new(),
                type_: type_.into(),
                name,
                host,
                port,
                password,
                cipher,
                sni,
                udp,
            };
            match add_server(&mut cfg, server) {
                Ok(s) => {
                    if let Err(e) = store.save(&cfg) {
                        return fail("config", e.to_string());
                    }
                    ok(json!({ "id": s.id, "name": s.name }))
                }
                Err(e) => fail("server", e.to_string()),
            }
        }
        ServersCmd::List { json } => {
            let _ = json;
            let servers: Vec<Value> = cfg
                .servers
                .iter()
                .map(|s| json!({ "id": s.id, "type": s.type_, "name": s.name, "host": s.host, "port": s.port }))
                .collect();
            ok(json!({ "servers": servers }))
        }
        ServersCmd::Remove { id } => match remove_server(&mut cfg, &id) {
            Ok(()) => {
                if let Err(e) = store.save(&cfg) {
                    return fail("config", e.to_string());
                }
                ok(json!({ "removed": id }))
            }
            Err(e) => fail("server", e.to_string()),
        },
        ServersCmd::Update { id, name, host, port, password, cipher, sni, udp } => {
            let idx = match cfg.servers.iter().position(|s| s.id == id) {
                Some(i) => i,
                None => return fail("server", format!("server not found: {id}")),
            };
            let mut s = cfg.servers[idx].clone();
            if let Some(v) = name { s.name = v; }
            if let Some(v) = host { s.host = v; }
            if let Some(v) = port { s.port = v; }
            if let Some(v) = password { s.password = v; }
            if let Some(v) = cipher { s.cipher = Some(v); }
            if let Some(v) = sni { s.sni = Some(v); }
            if let Some(v) = udp { s.udp = v; }
            match update_server(&mut cfg, s) {
                Ok(()) => {
                    if let Err(e) = store.save(&cfg) {
                        return fail("config", e.to_string());
                    }
                    ok(json!({ "updated": id }))
                }
                Err(e) => fail("server", e.to_string()),
            }
        }
    }
}

fn run_cmd(singbox_bin: PathBuf) -> CliResult {
    let (_, cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    let mut manager = CoreManager::new();
    if let Err(e) = manager.acquire_lock(&lock_path()) {
        return fail("lock", format!("another instance is running: {e}"));
    }
    let sb_cfg = match build_singbox_config(&cfg) {
        Ok(v) => v,
        Err(e) => return fail("backend", e.to_string()),
    };
    let (tx, rx) = watch::channel(false);
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async move {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                let _ = tx.send(true);
                let _ = manager.run_supervised(&singbox_bin, &sb_cfg, rx).await;
            }
            res = manager.run_supervised(&singbox_bin, &sb_cfg, rx) => {
                if let Err(e) = res {
                    return fail("backend", e.to_string());
                }
            }
        }
        ok(json!({ "stopped": true }))
    })
}
```

> 说明：`run` 通过 `tokio::select!` 同时监听 Ctrl-C 与子进程监督循环；`run_supervised` 内部已处理 stop 信号。CLI 测试只覆盖"缺失二进制时报错"，不跑真实循环。

- [ ] **Step 4: 门禁**

Run: `cargo test -p pappus-cli`、`cargo test --workspace`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(cli): run/servers/mode/config/status commands with JSON output"
```

---

### Task 9: 仓库卫生（README、LICENSE、CI、sing-box 获取脚本）

**Files:**
- Create: `README.md`、`LICENSE`、`CONTRIBUTING.md`、`.github/workflows/ci.yml`、`scripts/fetch-singbox.sh`

**Interfaces:**
- Consumes: 全部已完成代码
- Produces: 仓库文档与 CI；`resources/sing-box/` 目录约定（脚本执行后生成 `VERSION` 与二进制）

- [ ] **Step 1: 先建文档**

`README.md`：

```markdown
# Pappus（蒲羽）

轻量跨平台 Trojan / Shadowsocks 代理客户端。基于 Tauri 2 + Rust + sing-box，支持 macOS（Apple Silicon）与 Linux（x86_64），GUI 与 CLI 共用核心。

## 当前进度

M1（core + CLI）已就绪，GUI（Tauri）在 M2 开始。

## 构建

cargo build --workspace
cargo test --workspace

## CLI

pappus run --singbox-bin <path>
pappus servers add trojan <name> <host> <port> <password> [--sni <sni>]
pappus servers list --json
pappus servers remove <id>
pappus servers update <id> [--name <n>] [--host <h>] [--port <p>] [--password <p>]
pappus mode set <global|pac|manual>
pappus config validate
pappus status --json

配置目录：PAPPUS_CONFIG_DIR 优先；macOS ~/Library/Application Support/pappus，Linux ~/.config/pappus。

## 许可证

GPL-3.0-or-later（随包分发 sing-box，其同为 GPLv3）。
```

`CONTRIBUTING.md`：

```markdown
# 贡献指南

- 每个变更一个任务粒度提交，commit message 遵循 conventional commits（feat/fix/test/chore/docs）
- 提交前必须通过：cargo fmt --check、cargo clippy --workspace -- -D warnings、cargo test --workspace
- 测试不得依赖真实 sing-box，使用 stub
- 日志禁止输出完整密码
- 新增协议/功能优先在 core 层实现，GUI/CLI 只做入口
```

- [ ] **Step 2: 运行确认失败**

Run: `test -f README.md && test -f CONTRIBUTING.md`
Expected: FAIL（文件不存在）

- [ ] **Step 3: 补 LICENSE 与 CI 与脚本**

获取 GPL-3.0 全文（任一可用来源）：

```bash
curl -fL https://www.gnu.org/licenses/gpl-3.0.txt -o LICENSE
```

若网络不可用，用 `cp /usr/share/common-licenses/GPL-3 LICENSE`（Debian/Ubuntu）或从本机其他 GPLv3 项目复制；LICENSE 必须为完整 GPL-3.0 文本，不得用占位。

`.github/workflows/ci.yml`：

```yaml
name: CI

on:
  push:
  pull_request:

jobs:
  test:
    strategy:
      matrix:
        os: [macos-14, ubuntu-22.04]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - run: cargo fmt --check
      - run: cargo clippy --workspace -- -D warnings
      - run: cargo test --workspace
```

`scripts/fetch-singbox.sh`（需 `chmod +x`）：

```bash
#!/usr/bin/env bash
set -euo pipefail
# usage: scripts/fetch-singbox.sh <version> <arch>   arch: arm64 | x64
VERSION="${1:?usage: fetch-singbox.sh <version> <arch>}"
ARCH="${2:?usage: fetch-singbox.sh <version> <arch>}"
case "$(uname -s)-${ARCH}" in
  Darwin-arm64)   ASSET="sing-box-${VERSION}-darwin-arm64.tar.gz" ;;
  Darwin-x86_64)  ASSET="sing-box-${VERSION}-darwin-amd64.tar.gz" ;;
  Linux-x86_64)   ASSET="sing-box-${VERSION}-linux-amd64.tar.gz" ;;
  *) echo "unsupported platform: $(uname -s) ${ARCH}" >&2; exit 1 ;;
esac
URL="https://github.com/SagerNet/sing-box/releases/download/v${VERSION}/${ASSET}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "${ROOT}/resources/sing-box"
TMP="$(mktemp -d)"
curl -fL "${URL}" -o "${TMP}/${ASSET}"
tar -xzf "${TMP}/${ASSET}" -C "${TMP}"
find "${TMP}" -type f -name sing-box -exec chmod +x {} \; -exec cp {} "${ROOT}/resources/sing-box/sing-box" \;
echo "${VERSION}" > "${ROOT}/resources/sing-box/VERSION"
rm -rf "${TMP}"
```

- [ ] **Step 4: 门禁与提交**

Run: `cargo test --workspace`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`、`bash -n scripts/fetch-singbox.sh`
Expected: 全部 PASS

```bash
git add -A
git commit -m "chore: repo docs, GPLv3 license, CI workflow and sing-box fetch script"
```

---

## M1 完成标准（对照需求文档/PRD）

- [x] workspace 可构建，`cargo test --workspace` 全绿
- [x] `config.json` 原子读写、校验、损坏自愈（Task 2 测试覆盖）
- [x] 服务器 CRUD 与延迟测试可用（Task 3）
- [x] `ss://` / `trojan://` 解析与生成可用（Task 4）
- [x] sing-box 配置生成锁定（Task 5 断言覆盖）
- [x] 锁文件 + 子进程启停 + 退避重启（Task 6）
- [x] 日志内存环 + 文件轮转 + 脱敏（Task 7）
- [x] CLI 全命令带 `--json` 输出（Task 8）
- [x] README / LICENSE / CONTRIBUTING / CI / sing-box 脚本（Task 9）

## 执行记录（2026-08-11）

- Task 1 `f731b09`、Task 2 `8b4eb75`、Task 3 `3551486`、Task 4 `6e107a0`、Task 5 `6f58358`、Task 6 `eb8e4f0`、Task 7 `1304a06`、Task 8 `d4703a8`、Task 9 `c3d96f8`
- 门禁全绿：`cargo test --workspace`（core 26 + cli 2 + smoke 1）、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`、`bash -n scripts/fetch-singbox.sh`
- 已接受的实现偏差：`add_server` 在无选中服务器时自动选中首个添加的服务器（更符合使用习惯，含测试覆盖）
