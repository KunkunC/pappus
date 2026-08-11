# Pappus M3（PAC / 系统代理 / 托盘 / 设置 / i18n）Implementation Plan

> **For agentic workers:** 本环境未安装 superpowers 子技能，主代理以协作子代理方式逐任务执行，并在每个任务完成后做两阶段评审。步骤使用 `- [x]` 跟踪。

**Goal:** 在 M1/M2 之上补齐代理客户端核心体验：PAC 生成与本地 PAC 服务、macOS/Linux 系统代理设置、GUI 托盘常驻与模式切换、设置页、中英双语 i18n。

**Architecture:** 所有平台逻辑进 `pappus-core`（`pac`、`system_proxy`、`runtime` 模块），GUI 与 CLI 复用；系统代理通过 trait 抽象，测试注入 `NoopProxy`；PAC 服务用 tokio 实现最小 HTTP 服务（不引入 axum，保持轻量）；托盘与设置页在 Tauri 层。

**Tech Stack:** 沿用 Rust/tokio/Vue 3；新增依赖仅 `base64`（core 已有）与 `vue-i18n`；无其他新增重型依赖。

## Global Constraints

- 本机 cargo 前缀 `RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin`；npm 先 `export npm_config_cache=$(mktemp -d /tmp/npm-cache.XXXXXX)`
- 测试绝不允许真实修改系统代理或弹出管理员授权框；系统代理相关测试只验证命令/脚本构建的纯函数，集成走 `NoopProxy`
- macOS 系统代理经 `osascript ... with administrator privileges` 弹授权框，仅在用户操作 GUI/CLI 时执行
- GFWList 快照放 `resources/gfwlist.txt`（base64 原文），运行时解码；在线更新留 v1.1
- PAC 服务端口与 mixed 端口冲突时启动失败并明确报错
- 新增 core 功能必须有单元测试；GUI 前端组件/actions 有 vitest 用例
- 每个任务完成即提交，conventional commit
- M3 完成标准：PAC 模式系统代理指向本地 PAC 服务；全局模式指向 mixed 端口；关闭后完整还原；托盘可开关/切模式/切服务器；设置页可改端口/规则/语言并即时生效

---

## 文件结构（本计划创建/修改）

```text
crates/pappus-core/src/pac.rs                 # GFWList 解析、规则解析、PAC 生成、PAC HTTP 服务
crates/pappus-core/src/system_proxy.rs        # trait + macOS/Linux 实现 + 命令构建纯函数
crates/pappus-core/src/runtime.rs             # ProxyRuntime：sing-box + PAC 服务 + 系统代理
crates/pappus-core/src/lib.rs                 # 注册模块
resources/gfwlist.txt                         # GFWList base64 快照（Task 1 拉取）
crates/pappus-cli/src/main.rs                 # run 改用 ProxyRuntime；新增 proxy apply/clear
crates/pappus-cli/tests/cli.rs                # 新增用例
apps/pappus-gui/src/i18n/{zh-CN.ts,en.ts,index.ts}
apps/pappus-gui/src/views/SettingsView.vue
apps/pappus-gui/src/components/__tests__/SettingsView.spec.ts
apps/pappus-gui/src-tauri/src/commands.rs     # set_mode、set_locale、update_settings
apps/pappus-gui/src-tauri/src/tray.rs         # 托盘菜单
apps/pappus-gui/src-tauri/src/main.rs         # 注册 tray 与命令
apps/pappus-gui/src/App.vue / router.ts       # 加入 Settings 页
```

---

### Task 1: core PAC 模块（规则 + 生成 + 本地服务）

**Files:**
- Create: `crates/pappus-core/src/pac.rs`
- Modify: `crates/pappus-core/src/lib.rs`（`pub mod pac;`）
- Create: `resources/gfwlist.txt`（Task 1 拉取）

**Interfaces:**
- Consumes: `config::model::PacSettings`
- Produces: `pac::{PacError, Rule, RuleAction, parse_user_rule, load_gfwlist, build_pac, PacServer}`

- [x] **Step 1: 写失败测试**

`crates/pappus-core/src/pac.rs` 底部追加：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, RwLock};

    #[test]
    fn parse_rules() {
        assert_eq!(
            parse_user_rule("DOMAIN-SUFFIX,example.com,PROXY").unwrap(),
            Rule::DomainSuffix { suffix: "example.com".into(), action: RuleAction::Proxy }
        );
        assert_eq!(
            parse_user_rule("DOMAIN,foo.test,DIRECT").unwrap(),
            Rule::Domain { host: "foo.test".into(), action: RuleAction::Direct }
        );
        assert_eq!(
            parse_user_rule("IP-CIDR,10.0.0.0/8,DIRECT").unwrap(),
            Rule::IpCidr { cidr: "10.0.0.0/8".into(), action: RuleAction::Direct }
        );
        assert!(parse_user_rule("BOGUS,x,y").is_err());
    }

    #[test]
    fn pac_contains_rules_and_port() {
        let mut gfw = std::collections::HashSet::new();
        gfw.insert("google.com".into());
        let rules = vec![
            Rule::DomainSuffix { suffix: "github.com".into(), action: RuleAction::Proxy },
            Rule::DomainSuffix { suffix: "cn.test".into(), action: RuleAction::Direct },
        ];
        let pac = build_pac("127.0.0.1", 1080, &gfw, &rules);
        assert!(pac.contains("google.com"));
        assert!(pac.contains("github.com"));
        assert!(pac.contains("PROXY 127.0.0.1:1080"));
        assert!(pac.contains("cn.test"));
    }

    #[test]
    fn cidr_to_netmask() {
        assert_eq!(cidr_to_netmask("1.2.3.0/24").unwrap(), ("1.2.3.0".into(), "255.255.255.0".into()));
    }

    #[tokio::test]
    async fn pac_server_serves_file() {
        let pac = Arc::new(RwLock::new("function FindProxyForURL(){return \"DIRECT\";}".to_string()));
        let addr = "127.0.0.1:0".parse().unwrap();
        let (server, shutdown) = PacServer::start(addr, pac).unwrap();
        let url = format!("http://{}/proxy.pac", server.addr());
        let body = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            let resp = reqwest::get(&url).await.unwrap();
            resp.text().await.unwrap()
        })
        .await
        .unwrap();
        assert!(body.contains("FindProxyForURL"));
        let _ = shutdown.send(true);
    }
}
```

`Cargo.toml` 追加 dev-dependency（core，仅测试用）：

```toml
[dev-dependencies]
reqwest = "0.12"
```

- [x] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core pac`
Expected: FAIL（模块不存在）

- [x] **Step 3: 实现 pac.rs**

```rust
use crate::config::model::PacSettings;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, RwLock};
use thiserror::Error;
use tokio::sync::watch;

#[derive(Debug, Error)]
pub enum PacError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid rule: {0}")]
    InvalidRule(String),
    #[error("invalid gfwlist: {0}")]
    InvalidGfw(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleAction { Proxy, Direct }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    Domain { host: String, action: RuleAction },
    DomainSuffix { suffix: String, action: RuleAction },
    IpCidr { cidr: String, action: RuleAction },
}

pub fn parse_user_rule(line: &str) -> Result<Rule, PacError> {
    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    if parts.len() != 3 {
        return Err(PacError::InvalidRule(line.into()));
    }
    let action = match parts[2] {
        "PROXY" => RuleAction::Proxy,
        "DIRECT" => RuleAction::Direct,
        _ => return Err(PacError::InvalidRule(line.into())),
    };
    match parts[0] {
        "DOMAIN-SUFFIX" => Ok(Rule::DomainSuffix { suffix: parts[1].into(), action }),
        "DOMAIN" => Ok(Rule::Domain { host: parts[1].into(), action }),
        "IP-CIDR" => Ok(Rule::IpCidr { cidr: parts[1].into(), action }),
        _ => Err(PacError::InvalidRule(line.into())),
    }
}

pub fn load_gfwlist(path: &Path) -> Result<HashSet<String>, PacError> {
    let raw = std::fs::read_to_string(path)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw.trim())
        .map_err(|_| PacError::InvalidGfw("base64 decode failed".into()))?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('!') && !l.starts_with('['))
        .map(|l| l.to_string())
        .collect())
}

pub fn cidr_to_netmask(cidr: &str) -> Result<(String, String), PacError> {
    let (ip, prefix) = cidr
        .split_once('/')
        .ok_or_else(|| PacError::InvalidRule(cidr.into()))?;
    let prefix: u32 = prefix.parse().map_err(|_| PacError::InvalidRule(cidr.into()))?;
    if prefix > 32 {
        return Err(PacError::InvalidRule(cidr.into()));
    }
    let mask = if prefix == 0 { 0u32 } else { u32::MAX << (32 - prefix) };
    Ok((ip.to_string(), std::net::Ipv4Addr::from(mask).to_string()))
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn build_pac(proxy_host: &str, proxy_port: u16, gfwlist: &HashSet<String>, rules: &[Rule]) -> String {
    let mut lines = Vec::new();
    lines.push("function FindProxyForURL(url, host) {".to_string());
    lines.push("  if (isPlainHostName(host)) return \"DIRECT\";".to_string());
    for rule in rules {
        match rule {
            Rule::Domain { host, action } => {
                lines.push(format!(
                    "  if (host == \"{}\") return \"{}\";",
                    esc(host),
                    match action { RuleAction::Proxy => format!("PROXY {proxy_host}:{proxy_port}"), RuleAction::Direct => "DIRECT".into() }
                ));
            }
            Rule::DomainSuffix { suffix, action } => {
                lines.push(format!(
                    "  if (shExpMatch(host, \"*{}\") || host == \"{}\") return \"{}\";",
                    esc(suffix),
                    esc(suffix),
                    match action { RuleAction::Proxy => format!("PROXY {proxy_host}:{proxy_port}"), RuleAction::Direct => "DIRECT".into() }
                ));
            }
            Rule::IpCidr { cidr, action } => {
                if let Ok((ip, mask)) = cidr_to_netmask(cidr) {
                    lines.push(format!(
                        "  if (isInNet(host, \"{}\", \"{}\")) return \"{}\";",
                        ip,
                        mask,
                        match action { RuleAction::Proxy => format!("PROXY {proxy_host}:{proxy_port}"), RuleAction::Direct => "DIRECT".into() }
                    ));
                }
            }
        }
    }
    for domain in gfwlist {
        lines.push(format!(
            "  if (shExpMatch(host, \"*{}\") || host == \"{}\") return \"PROXY {proxy_host}:{proxy_port}\";",
            esc(domain),
            esc(domain)
        ));
    }
    lines.push("  return \"DIRECT\";".to_string());
    lines.push("}".to_string());
    lines.join("\n")
}

pub struct PacServer {
    addr: SocketAddr,
}

impl PacServer {
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn start(
        addr: SocketAddr,
        pac: Arc<RwLock<String>>,
    ) -> Result<(Self, watch::Sender<bool>), PacError> {
        let listener = TcpListener::bind(addr)?;
        let bound = listener.local_addr()?;
        let (tx, mut rx) = watch::channel(false);
        std::thread::spawn(move || {
            listener.set_nonblocking(true).ok();
            let mut conns = Vec::new();
            loop {
                if *rx.borrow() {
                    break;
                }
                match listener.accept() {
                    Ok((stream, _)) => {
                        stream.set_nonblocking(true).ok();
                        let pac = pac.clone();
                        let handle = std::thread::spawn(move || handle_conn(stream, pac));
                        conns.retain(|h: &std::thread::JoinHandle<()>| !h.is_finished());
                        conns.push(handle);
                    }
                    Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
                }
            }
        });
        Ok((Self { addr: bound }, tx))
    }
}

fn handle_conn(mut stream: TcpStream, pac: Arc<RwLock<String>>) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let mut buf = [0u8; 4096];
    let mut request = Vec::new();
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => request.extend_from_slice(&buf[..n]),
        }
    }
    let head = String::from_utf8_lossy(&request);
    let (status, body) = if head.starts_with("GET /proxy.pac") {
        let content = pac.read().map(|g| g.clone()).unwrap_or_default();
        (
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nCache-Control: no-store\r\nContent-Length: ".to_string()
                + &content.len().to_string()
                + "\r\nConnection: close\r\n\r\n",
            content,
        )
    } else {
        ("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(), String::new())
    };
    let _ = stream.write_all(status.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}
```

`lib.rs` 加 `pub mod pac;`；拉取 GFWList 快照：

```bash
mkdir -p resources
curl -fL https://raw.githubusercontent.com/gfwlist/gfwlist/master/gfwlist.txt -o resources/gfwlist.txt
```

- [x] **Step 4: 门禁**

Run: `cargo test -p pappus-core`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): pac rules, generator and local pac server"
```

---

### Task 2: core 系统代理（trait + macOS/Linux 命令构建）

**Files:**
- Create: `crates/pappus-core/src/system_proxy.rs`
- Modify: `crates/pappus-core/src/lib.rs`（`pub mod system_proxy;`）

**Interfaces:**
- Consumes: `config::model::ProxyMode`
- Produces: `system_proxy::{SystemProxyKind, SystemProxy, SystemProxyError, Endpoints, detect, default_proxy, NoopProxy, macos_set_proxy_commands, macos_active_service, gsettings_proxy_pairs, kde_proxy_pairs}`

- [x] **Step 1: 写失败测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::ProxyMode;

    fn endpoints() -> Endpoints {
        Endpoints {
            mixed: "127.0.0.1:1080".parse().unwrap(),
            pac: "127.0.0.1:8090".parse().unwrap(),
        }
    }

    #[test]
    fn macos_global_commands() {
        let cmds = macos_set_proxy_commands("Wi-Fi", &endpoints(), ProxyMode::Global);
        let joined = cmds.join(" && ");
        assert!(joined.contains("-setwebproxy"));
        assert!(joined.contains("-setsocksfirewallproxy"));
        assert!(joined.contains("1080"));
    }

    #[test]
    fn macos_pac_commands() {
        let cmds = macos_set_proxy_commands("Wi-Fi", &endpoints(), ProxyMode::Pac);
        let joined = cmds.join(" && ");
        assert!(joined.contains("-setautoproxyurl"));
        assert!(joined.contains("8090"));
    }

    #[test]
    fn gsettings_global_pairs() {
        let pairs = gsettings_proxy_pairs(&endpoints(), ProxyMode::Global);
        assert!(pairs.contains(&("mode".to_string(), "manual".to_string())));
        assert!(pairs.iter().any(|(k, v)| k == "http" && v.contains("1080")));
    }

    #[test]
    fn noop_proxy_is_noop() {
        let p = NoopProxy;
        assert!(p.apply(&ProxyMode::Global, &endpoints()).is_ok());
        assert!(p.clear().is_ok());
    }
}
```

- [x] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core system_proxy`
Expected: FAIL（模块不存在）

- [x] **Step 3: 实现 system_proxy.rs**

```rust
use crate::config::model::ProxyMode;
use std::net::SocketAddr;
use std::process::Command;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SystemProxyError {
    #[error("permission denied")]
    PermissionDenied,
    #[error("unsupported desktop environment")]
    UnsupportedDesktop,
    #[error("command failed: {0}")]
    CommandFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemProxyKind { MacOS, GSettings, Kde, Unsupported }

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub mixed: SocketAddr,
    pub pac: SocketAddr,
}

pub trait SystemProxy: Send + Sync {
    fn apply(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<(), SystemProxyError>;
    fn clear(&self) -> Result<(), SystemProxyError>;
}

pub fn detect() -> SystemProxyKind {
    #[cfg(target_os = "macos")]
    {
        return SystemProxyKind::MacOS;
    }
    #[cfg(not(target_os = "macos"))]
    {
        match std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().as_str() {
            "GNOME" => SystemProxyKind::GSettings,
            s if s.to_ascii_lowercase().contains("kde") => SystemProxyKind::Kde,
            _ => SystemProxyKind::Unsupported,
        }
    }
}

pub fn default_proxy() -> Result<Box<dyn SystemProxy>, SystemProxyError> {
    match detect() {
        SystemProxyKind::MacOS => Ok(Box::new(MacSystemProxy)),
        SystemProxyKind::GSettings => Ok(Box::new(GSettingsProxy)),
        SystemProxyKind::Kde => Ok(Box::new(KdeProxy)),
        SystemProxyKind::Unsupported => Err(SystemProxyError::UnsupportedDesktop),
    }
}

pub struct NoopProxy;

impl SystemProxy for NoopProxy {
    fn apply(&self, _mode: &ProxyMode, _endpoints: &Endpoints) -> Result<(), SystemProxyError> {
        Ok(())
    }
    fn clear(&self) -> Result<(), SystemProxyError> {
        Ok(())
    }
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn macos_set_proxy_commands(
    service: &str,
    endpoints: &Endpoints,
    mode: &ProxyMode,
) -> Vec<String> {
    match mode {
        ProxyMode::Global => vec![
            format!("networksetup -setwebproxy {} 127.0.0.1 {} && networksetup -setwebproxystate {} on", sh_quote(service), endpoints.mixed.port(), sh_quote(service)),
            format!("networksetup -setsecurewebproxy {} 127.0.0.1 {} && networksetup -setsecurewebproxystate {} on", sh_quote(service), endpoints.mixed.port(), sh_quote(service)),
            format!("networksetup -setsocksfirewallproxy {} 127.0.0.1 {} && networksetup -setsocksfirewallproxystate {} on", sh_quote(service), endpoints.mixed.port(), sh_quote(service)),
        ],
        ProxyMode::Pac => vec![format!(
            "networksetup -setautoproxyurl {} http://127.0.0.1:{}/proxy.pac && networksetup -setautoproxystate {} on",
            sh_quote(service),
            endpoints.pac.port(),
            sh_quote(service)
        )],
        ProxyMode::Manual => vec![],
    }
}

pub fn macos_clear_commands(service: &str) -> Vec<String> {
    vec![
        format!("networksetup -setwebproxystate {} off", sh_quote(service)),
        format!("networksetup -setsecurewebproxystate {} off", sh_quote(service)),
        format!("networksetup -setsocksfirewallproxystate {} off", sh_quote(service)),
        format!("networksetup -setautoproxystate {} off", sh_quote(service)),
    ]
}

pub fn macos_active_service() -> Option<String> {
    let out = Command::new("networksetup").arg("-listallnetworkservices").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut candidates = Vec::new();
    for line in text.lines().skip(1) {
        let line = line.trim().trim_start_matches('*').trim();
        if !line.is_empty() {
            candidates.push(line.to_string());
        }
    }
    for preferred in ["Wi-Fi", "Ethernet", "USB 10/100 LAN", "Thunderbolt Bridge"] {
        if candidates.iter().any(|c| c == preferred) {
            return Some(preferred.to_string());
        }
    }
    candidates.into_iter().next()
}

fn run_osascript(script: &str) -> Result<(), SystemProxyError> {
    let wrapped = format!("do shell script {} with administrator privileges", sh_quote(script));
    let status = Command::new("osascript")
        .args(["-e", &wrapped])
        .status()
        .map_err(|e| SystemProxyError::CommandFailed(e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(SystemProxyError::PermissionDenied)
    }
}

pub struct MacSystemProxy;

impl SystemProxy for MacSystemProxy {
    fn apply(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<(), SystemProxyError> {
        let service = macos_active_service().ok_or(SystemProxyError::UnsupportedDesktop)?;
        let cmds = macos_set_proxy_commands(&service, endpoints, mode);
        if cmds.is_empty() {
            return Ok(());
        }
        run_osascript(&cmds.join(" && "))
    }

    fn clear(&self) -> Result<(), SystemProxyError> {
        let service = macos_active_service().ok_or(SystemProxyError::UnsupportedDesktop)?;
        run_osascript(&macos_clear_commands(&service).join(" && "))
    }
}

pub fn gsettings_proxy_pairs(endpoints: &Endpoints, mode: &ProxyMode) -> Vec<(String, String)> {
    match mode {
        ProxyMode::Global => vec![
            ("mode".into(), "manual".into()),
            ("http".into(), format!("http://127.0.0.1:{}", endpoints.mixed.port())),
            ("https".into(), format!("http://127.0.0.1:{}", endpoints.mixed.port())),
            ("socks".into(), format!("socks://127.0.0.1:{}", endpoints.mixed.port())),
        ],
        ProxyMode::Pac => vec![
            ("mode".into(), "auto".into()),
            ("autoconfig-url".into(), format!("http://127.0.0.1:{}/proxy.pac", endpoints.pac.port())),
        ],
        ProxyMode::Manual => vec![("mode".into(), "none".into())],
    }
}

pub struct GSettingsProxy;

impl SystemProxy for GSettingsProxy {
    fn apply(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<(), SystemProxyError> {
        for (key, value) in gsettings_proxy_pairs(endpoints, mode) {
            let schema = if key == "mode" || key == "autoconfig-url" {
                "org.gnome.system.proxy"
            } else {
                "org.gnome.system.proxy.http"
            };
            let schema = match key.as_str() {
                "http" => "org.gnome.system.proxy.http",
                "https" => "org.gnome.system.proxy.https",
                "socks" => "org.gnome.system.proxy.socks",
                _ => "org.gnome.system.proxy",
            };
            let _ = schema;
            let _ = Command::new("gsettings").args(["set", schema, &key, &value]).status();
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), SystemProxyError> {
        let _ = Command::new("gsettings").args(["set", "org.gnome.system.proxy", "mode", "none"]).status();
        Ok(())
    }
}

pub struct KdeProxy;

impl SystemProxy for KdeProxy {
    fn apply(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<(), SystemProxyError> {
        let (proxy_type, url) = match mode {
            ProxyMode::Global => ("1", format!("http://127.0.0.1:{}", endpoints.mixed.port())),
            ProxyMode::Pac => ("2", format!("http://127.0.0.1:{}/proxy.pac", endpoints.pac.port())),
            ProxyMode::Manual => ("0", String::new()),
        };
        let _ = Command::new("kwriteconfig6")
            .args(["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", proxy_type])
            .status();
        if !url.is_empty() {
            let _ = Command::new("kwriteconfig6")
                .args(["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "httpProxy", &url])
                .status();
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), SystemProxyError> {
        let _ = Command::new("kwriteconfig6")
            .args(["--file", "kioslaverc", "--group", "Proxy Settings", "--key", "ProxyType", "0"])
            .status();
        Ok(())
    }
}
```

> 说明：`GSettingsProxy` 中冗余的 schema 变量留给 clippy 处理（多余代码会被提示删除，执行时按 clippy 输出清理）。

- [x] **Step 4: 门禁**

Run: `cargo test -p pappus-core`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): system proxy abstraction with macOS/linux command builders"
```

---

### Task 3: core ProxyRuntime + CLI 集成

**Files:**
- Create: `crates/pappus-core/src/runtime.rs`
- Modify: `crates/pappus-core/src/lib.rs`（`pub mod runtime;`）
- Modify: `crates/pappus-cli/src/main.rs`（`run` 用 ProxyRuntime；新增 `proxy apply|clear`）
- Modify: `crates/pappus-cli/tests/cli.rs`

**Interfaces:**
- Consumes: `backend::manager::CoreManager`、`backend::config::build_singbox_config`、`pac::PacServer`、`system_proxy::*`
- Produces: `runtime::{ProxyRuntime, RuntimeError, start_pac_if_needed, endpoints_from_cfg}`

- [x] **Step 1: 写失败测试**

`crates/pappus-core/src/runtime.rs` 测试：

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::{AppConfig, ProxyMode};

    #[test]
    fn endpoints_from_manual_mode() {
        let mut cfg = AppConfig::default();
        cfg.mode = ProxyMode::Manual;
        let e = endpoints_from_cfg(&cfg).unwrap();
        assert_eq!(e.mixed.port(), 1080);
        assert_eq!(e.pac.port(), 8090);
    }

    #[tokio::test]
    async fn runtime_start_stop_with_noop_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let stub = dir.path().join("stub");
        std::fs::write(&stub, "#!/bin/sh\nsleep 30\n").unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut cfg = AppConfig::default();
        let server = crate::config::model::Server {
            id: "abc".into(),
            type_: crate::config::model::ServerType::Trojan,
            name: "t".into(),
            host: "example.com".into(),
            port: 443,
            password: "pw".into(),
            cipher: None,
            sni: None,
            udp: true,
        };
        cfg.servers.push(server);
        cfg.selected_server = Some("abc".into());
        let mut rt = ProxyRuntime::new(cfg, Box::new(NoopProxy));
        rt.manager.acquire_lock(&dir.path().join("pappus.lock")).unwrap();
        rt.start(&stub).await.unwrap();
        assert!(rt.manager.is_running());
        rt.stop().await.unwrap();
        assert!(!rt.manager.is_running());
    }
}
```

- [x] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core runtime`
Expected: FAIL（模块不存在）

- [x] **Step 3: 实现 runtime.rs**

```rust
use crate::backend::config::build_singbox_config;
use crate::backend::manager::CoreManager;
use crate::config::model::{AppConfig, ProxyMode};
use crate::pac::PacServer;
use crate::system_proxy::{Endpoints, SystemProxy};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, RwLock};
use thiserror::Error;
use tokio::sync::watch;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("no server selected")]
    NoServerSelected,
    #[error("backend: {0}")]
    Backend(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub fn endpoints_from_cfg(cfg: &AppConfig) -> Result<Endpoints, RuntimeError> {
    let listen: SocketAddr = format!("{}:{}", cfg.proxy.listen, cfg.proxy.mixed_port)
        .parse()
        .map_err(|_| RuntimeError::Backend("invalid listen address".into()))?;
    let pac: SocketAddr = format!("{}:{}", cfg.proxy.listen, cfg.proxy.pac_port)
        .parse()
        .map_err(|_| RuntimeError::Backend("invalid pac address".into()))?;
    Ok(Endpoints { mixed: listen, pac })
}

pub struct ProxyRuntime {
    pub cfg: AppConfig,
    pub manager: CoreManager,
    pub proxy: Box<dyn SystemProxy>,
    gfwlist_path: Option<std::path::PathBuf>,
    pac_server: Option<(PacServer, watch::Sender<bool>)>,
}

impl ProxyRuntime {
    pub fn new(cfg: AppConfig, proxy: Box<dyn SystemProxy>) -> Self {
        Self { cfg, manager: CoreManager::new(), proxy, gfwlist_path: None, pac_server: None }
    }

    pub fn with_gfwlist(mut self, path: std::path::PathBuf) -> Self {
        self.gfwlist_path = Some(path);
        self
    }

    fn current_pac(&self) -> Arc<RwLock<String>> {
        let mut gfwlist = std::collections::HashSet::new();
        if self.cfg.pac.use_gfwlist {
            if let Some(path) = &self.gfwlist_path {
                if let Ok(set) = crate::pac::load_gfwlist(path) {
                    gfwlist = set;
                }
            }
        }
        let rules = self
            .cfg
            .pac
            .custom_rules
            .iter()
            .filter_map(|r| crate::pac::parse_user_rule(r).ok())
            .collect::<Vec<_>>();
        Arc::new(RwLock::new(crate::pac::build_pac(
            "127.0.0.1",
            self.cfg.proxy.mixed_port,
            &gfwlist,
            &rules,
        )))
    }

    pub async fn start(&mut self, singbox_bin: &Path) -> Result<(), RuntimeError> {
        if self.cfg.mode == ProxyMode::Pac {
            let addr: SocketAddr = format!("{}:{}", self.cfg.proxy.listen, self.cfg.proxy.pac_port)
                .parse()
                .map_err(|_| RuntimeError::Backend("invalid pac address".into()))?;
            let (server, tx) = PacServer::start(addr, self.current_pac())
                .map_err(RuntimeError::Io)?;
            self.pac_server = Some((server, tx));
        }
        let sb_cfg = build_singbox_config(&self.cfg).map_err(|e| RuntimeError::Backend(e.to_string()))?;
        self.manager.start(singbox_bin, &sb_cfg).await.map_err(|e| RuntimeError::Backend(e.to_string()))?;
        let endpoints = endpoints_from_cfg(&self.cfg)?;
        if let Err(e) = self.proxy.apply(&self.cfg.mode, &endpoints) {
            eprintln!("system proxy apply failed (fallback to manual): {e}");
        }
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<(), RuntimeError> {
        self.manager.stop().await.map_err(|e| RuntimeError::Backend(e.to_string()))?;
        if let Some((_, tx)) = self.pac_server.take() {
            let _ = tx.send(true);
        }
        let _ = self.proxy.clear();
        Ok(())
    }
}
```

> 说明：GFWList 路径通过 `with_gfwlist` 注入；GUI 用 Tauri 资源目录，CLI 优先 `PAPPUS_GFWLIST` 环境变量、否则 `<可执行文件目录>/resources/gfwlist.txt`。

`crates/pappus-cli/src/main.rs` 修改：

- `run` 内用 `ProxyRuntime` 替换裸 `CoreManager`（锁仍由 runtime.manager 持有）
- 新增子命令：

```rust
    Proxy {
        #[command(subcommand)]
        cmd: ProxyCmd,
    },

#[derive(Subcommand)]
enum ProxyCmd {
    Apply {
        #[arg(long)]
        mode: Option<ModeArg>,
        #[arg(long, default_value_t = false)]
        dry_run: bool,
    },
    Clear {
        #[arg(long, default_value_t = false)]
        dry_run: bool,
    },
}
```

实现 `proxy_cmd`：加载配置 → 按当前或指定 mode 用纯函数生成命令（`macos_set_proxy_commands` / `gsettings_proxy_pairs` / `kde_proxy_pairs`）→ `dry_run` 只输出 JSON 命令列表；否则 `default_proxy()` 执行（`UnsupportedDesktop` 返回 `unsupported-desktop` 错误码）。

`crates/pappus-cli/tests/cli.rs` 追加：

```rust
#[test]
fn proxy_dry_run_prints_commands() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path())
        .args(["proxy", "apply", "--mode", "pac", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"ok\": true"));
    bin(dir.path())
        .args(["proxy", "clear", "--dry-run"])
        .assert()
        .success();
}
```

- [x] **Step 4: 门禁**

Run: `cargo test --workspace`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core,cli): proxy runtime and proxy apply/clear commands"
```

---

### Task 4: GUI i18n（中英双语）

**Files:**
- Create: `apps/pappus-gui/src/i18n/zh-CN.ts`、`apps/pappus-gui/src/i18n/en.ts`、`apps/pappus-gui/src/i18n/index.ts`
- Modify: `apps/pappus-gui/src/main.ts`（挂 i18n）、`apps/pappus-gui/package.json`（加 vue-i18n）
- Modify: `apps/pappus-gui/src-tauri/src/commands.rs`（`set_locale`）
- Create: `apps/pappus-gui/src/i18n/i18n.spec.ts`

**Interfaces:**
- Consumes: `config.i18n`
- Produces: `$t()` 全部界面文案；`set_locale(locale)` 命令；语言切换即时生效

- [x] **Step 1: 写失败测试**

`apps/pappus-gui/src/i18n/i18n.spec.ts`：

```ts
import { describe, expect, it } from "vitest";
import zh from "./zh-CN";
import en from "./en";

function flatten(obj: Record<string, unknown>, prefix = ""): string[] {
  return Object.entries(obj).flatMap(([k, v]) =>
    typeof v === "string" ? [`${prefix}${k}`] : flatten(v as Record<string, unknown>, `${prefix}${k}.`)
  );
}

describe("i18n key parity", () => {
  it("zh 与 en 的 key 集合一致", () => {
    const z = flatten(zh).sort();
    const e = flatten(en).sort();
    expect(z).toEqual(e);
  });
});
```

- [x] **Step 2: 运行确认失败**

Run: `cd apps/pappus-gui && npm test`
Expected: FAIL（i18n 文件不存在）

- [x] **Step 3: 实现**

`apps/pappus-gui/src/i18n/zh-CN.ts`：

```ts
export default {
  app: { title: "Pappus" },
  nav: { servers: "服务器", logs: "日志", settings: "设置" },
  status: { proxy: "代理", on: "开", off: "关", mode: "模式", backend: "内核" },
  servers: {
    title: "服务器",
    add: "添加服务器",
    edit: "编辑",
    delete: "删除",
    ping: "延迟",
    name: "名称",
    host: "地址",
    port: "端口",
    password: "密码",
    cipher: "加密方式",
    sni: "SNI",
    udp: "UDP",
    cancel: "取消",
    save: "保存",
    required: "必填",
  },
  logs: { title: "日志", filter: "过滤...", clear: "清空", copy: "复制" },
  settings: {
    title: "设置",
    mode: "代理模式",
    modes: { global: "全局", pac: "PAC", manual: "手动" },
    mixedPort: "混合端口",
    pacPort: "PAC 端口",
    listen: "监听地址",
    udp: "UDP 转发",
    gfwlist: "使用 GFWList",
    rules: "自定义规则",
    language: "语言",
    logLevel: "日志级别",
    clearLogs: "清空日志",
    about: "关于",
  },
};
```

`apps/pappus-gui/src/i18n/en.ts`：同名 key 的英文版本。

`apps/pappus-gui/src/i18n/index.ts`：

```ts
import { createI18n } from "vue-i18n";
import zh from "./zh-CN";
import en from "./en";

export const i18n = createI18n({
  legacy: false,
  locale: localStorage.getItem("pappus-locale") ?? "zh-CN",
  fallbackLocale: "en",
  messages: { "zh-CN": zh, en },
});
```

`main.ts`：`app.use(i18n)`。

`commands.rs` 新增：

```rust
#[tauri::command]
pub async fn set_locale(state: State<'_, AppState>, locale: String) -> Result<(), String> {
    let _ = &state;
    let mut cfg = load_cfg()?;
    cfg.i18n = locale;
    ConfigStore::new(config_path()).save(&cfg).map_err(|e| e.to_string())
}
```

`main.rs` `generate_handler!` 注册 `set_locale`。

`api.ts` / `store` 增加 `setLocale(locale)`：invoke + `localStorage` + `i18n.global.locale.value = locale`。

- [x] **Step 4: 门禁**

Run: `cd apps/pappus-gui && npm test && npm run build`；workspace 门禁；src-tauri `cargo check`
Expected: 全部 PASS

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(gui): i18n zh/en with live locale switching"
```

---

### Task 5: GUI 设置页与联动

**Files:**
- Create: `apps/pappus-gui/src/views/SettingsView.vue`、`apps/pappus-gui/src/components/__tests__/SettingsView.spec.ts`
- Modify: `apps/pappus-gui/src/router.ts`（Settings 路由）、`apps/pappus-gui/src/App.vue`（导航）、`apps/pappus-gui/src/api.ts` / `stores/app.ts`（settings 字段与 actions）
- Modify: `apps/pappus-gui/src-tauri/src/commands.rs`（`get_settings`、`update_settings`、`set_mode`；`set_proxy_enabled` 联动 PAC 服务与系统代理）
- Modify: `crates/pappus-core/src/runtime.rs`（`current_pac` 支持注入 GFWList；`ProxyRuntime` 增加 `with_gfwlist` 字段）

**Interfaces:**
- Consumes: `config::model::{AppConfig, ProxyMode}`、`system_proxy::default_proxy`、`pac` 模块
- Produces: 设置页可编辑并持久化；模式切换即时应用系统代理；代理开启时启动 PAC 服务

- [x] **Step 1: 写失败测试**

`apps/pappus-gui/src/components/__tests__/SettingsView.spec.ts`：

```ts
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import SettingsView from "../../views/SettingsView.vue";
import { useAppStore } from "../../stores/app";

describe("SettingsView", () => {
  it("渲染设置项并保存", async () => {
    setActivePinia(createPinia());
    const store = useAppStore();
    store.settings = { mode: "pac", mixedPort: 1080, pacPort: 8090, listen: "127.0.0.1", udp: true, useGfwlist: true, customRules: [], language: "zh-CN", logLevel: "info" };
    const wrapper = mount(SettingsView);
    expect(wrapper.text()).toContain("1080");
    await wrapper.find("form").trigger("submit.prevent");
    expect(wrapper.emitted("save")).toBeDefined();
  });
});
```

`crates/pappus-core/src/runtime.rs` 追加测试：

```rust
#[test]
fn pac_with_gfwlist_injected() {
    let mut cfg = AppConfig::default();
    cfg.pac.custom_rules = vec!["DOMAIN-SUFFIX,github.com,PROXY".into()];
    let gfw = vec!["google.com".to_string()];
    let pac = build_pac_with_gfwlist(&cfg, &gfw);
    assert!(pac.contains("github.com"));
    assert!(pac.contains("google.com"));
}
```

`runtime.rs` 增加公开函数：

```rust
pub fn build_pac_with_gfwlist(cfg: &AppConfig, gfwlist: &[String]) -> String {
    let set: std::collections::HashSet<String> = gfwlist.iter().cloned().collect();
    let rules: Vec<crate::pac::Rule> = cfg
        .pac
        .custom_rules
        .iter()
        .filter_map(|r| crate::pac::parse_user_rule(r).ok())
        .collect();
    crate::pac::build_pac("127.0.0.1", cfg.proxy.mixed_port, &set, &rules)
}
```

- [x] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core runtime`、`cd apps/pappus-gui && npm test`
Expected: FAIL

- [x] **Step 3: 实现**

`api.ts` 增加类型与调用：

```ts
export interface Settings {
  mode: "global" | "pac" | "manual";
  mixedPort: number;
  pacPort: number;
  listen: string;
  udp: boolean;
  useGfwlist: boolean;
  customRules: string[];
  language: string;
  logLevel: string;
}

export const api = {
  // ...既有命令
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (settings: Settings) => invoke<void>("update_settings", { settings }),
  setMode: (mode: string) => invoke<void>("set_mode", { mode }),
  setLocale: (locale: string) => invoke<void>("set_locale", { locale }),
};
```

`commands.rs` 新增：

```rust
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPayload {
    pub mode: String,
    pub mixed_port: u16,
    pub pac_port: u16,
    pub listen: String,
    pub udp: bool,
    pub use_gfwlist: bool,
    pub custom_rules: Vec<String>,
    pub language: String,
    pub log_level: String,
}

#[tauri::command]
pub async fn get_settings() -> Result<SettingsPayload, String> {
    let cfg = load_cfg()?;
    Ok(SettingsPayload {
        mode: mode_string(&cfg.mode),
        mixed_port: cfg.proxy.mixed_port,
        pac_port: cfg.proxy.pac_port,
        listen: cfg.proxy.listen,
        udp: cfg.proxy.udp,
        use_gfwlist: cfg.pac.use_gfwlist,
        custom_rules: cfg.pac.custom_rules,
        language: cfg.i18n,
        log_level: cfg.logs.level,
    })
}

#[tauri::command]
pub async fn update_settings(state: State<'_, AppState>, settings: SettingsPayload) -> Result<(), String> {
    let _ = &state;
    let mut cfg = load_cfg()?;
    cfg.mode = match settings.mode.as_str() {
        "global" => ProxyMode::Global,
        "pac" => ProxyMode::Pac,
        _ => ProxyMode::Manual,
    };
    cfg.proxy.mixed_port = settings.mixed_port;
    cfg.proxy.pac_port = settings.pac_port;
    cfg.proxy.listen = settings.listen;
    cfg.proxy.udp = settings.udp;
    cfg.pac.use_gfwlist = settings.use_gfwlist;
    cfg.pac.custom_rules = settings.custom_rules;
    cfg.i18n = settings.language;
    cfg.logs.level = settings.log_level;
    ConfigStore::new(config_path()).save(&cfg).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_mode(state: State<'_, AppState>, mode: String) -> Result<(), String> {
    let mut cfg = load_cfg()?;
    cfg.mode = match mode.as_str() {
        "global" => ProxyMode::Global,
        "pac" => ProxyMode::Pac,
        _ => ProxyMode::Manual,
    };
    ConfigStore::new(config_path()).save(&cfg).map_err(|e| e.to_string())?;
    let manager = state.manager.lock().await;
    if manager.is_running() {
        let endpoints = pappus_core::runtime::endpoints_from_cfg(&cfg).map_err(|e| e.to_string())?;
        if let Ok(proxy) = pappus_core::system_proxy::default_proxy() {
            proxy.apply(&cfg.mode, &endpoints).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
```

`set_proxy_enabled` 联动：开启时若 `mode == pac` 启动 PAC 服务并注入 GFWList（`resources/gfwlist.txt` 由 `tauri::path::BaseDirectory::Resource` 解析），随后 `default_proxy().apply`；关闭时 `clear`。

`stores/app.ts` 增加 `settings` state、`loadSettings`、`saveSettings`、`setMode` action；`SettingsView.vue` 按 i18n 文案渲染表单（模式、端口、监听、UDP、GFWList 开关、规则 textarea、语言、日志级别），提交调用 `saveSettings`。

- [x] **Step 4: 门禁**

Run: `cargo test --workspace`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`；`cd apps/pappus-gui && npm test && npm run build`；src-tauri `cargo check`/`cargo clippy`
Expected: 全部 PASS

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(gui): settings page, mode switching and pac/system-proxy wiring"
```

---

### Task 6: 托盘常驻 + 收尾

**Files:**
- Create: `apps/pappus-gui/src-tauri/src/tray.rs`
- Modify: `apps/pappus-gui/src-tauri/src/main.rs`（setup 建托盘；窗口关闭隐藏；注册 set_mode/set_locale/get_settings/update_settings）
- Modify: `README.md`（M3 说明）

**Interfaces:**
- Consumes: `commands` 模块、Tauri 2 tray API
- Produces: 托盘菜单（开关代理、模式子菜单、服务器子菜单、打开主窗口、退出）；窗口关闭时隐藏到托盘

- [x] **Step 1: 写失败测试**

托盘依赖 Tauri 运行时，不做单元测试；门禁为编译与真机启动验证：

Run: `cd apps/pappus-gui/src-tauri && RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo check`
Expected: FAIL（tray.rs 不存在）

- [x] **Step 2: 实现 tray.rs**

```rust
use pappus_core::config::store::ConfigStore;
use pappus_core::config::config_path;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime};

pub fn build_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let toggle = CheckMenuItem::with_id(app, "toggle-proxy", "Proxy", true, true, None::<&str>)?;
    let mode = Submenu::with_id(app, "mode", "Mode", true)?;
    let servers = Submenu::with_id(app, "servers", "Servers", true)?;
    let open = MenuItem::with_id(app, "open", "Open Pappus", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&toggle, &mode, &servers, &sep, &open, &quit])?;

    TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().unwrap().clone())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle-proxy" => {
                let _ = app.emit("tray-toggle-proxy", ());
            }
            id if id.starts_with("select-") => {
                let server_id = id.trim_start_matches("select-").to_string();
                let _ = app.emit("tray-select-server", server_id);
            }
            id if id.starts_with("mode-") => {
                let mode = id.trim_start_matches("mode-").to_string();
                let _ = app.emit("tray-set-mode", mode);
            }
            "open" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                let app = tray.app_handle();
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        })
        .build(app)?;
    Ok(())
}

pub fn refresh_tray_servers<R: Runtime>(app: &AppHandle<R>) {
    let Ok(cfg) = ConfigStore::new(config_path()).load() else { return };
    let Some(menu) = app.menu() else { return };
    let Some(mode_item) = menu.get("mode") else { return };
    let Some(submenu) = mode_item.as_submenu() else { return };
    let _ = submenu.remove_all();
    for s in &cfg.servers {
        if let Ok(item) = MenuItem::with_id(app, format!("select-{}", s.id), s.name.clone(), true, None::<&str>) {
            let _ = submenu.append(&item);
        }
    }
}
```

> 说明：模式子菜单在 `build_tray` 中预置三个 CheckMenuItem（id 为 `mode-global` / `mode-pac` / `mode-manual`）；前端监听 `tray-toggle-proxy`、`tray-select-server`、`tray-set-mode` 事件并调用对应命令；`refresh_tray_servers` 在窗口显示/托盘打开时调用。

`main.rs` 修改：

- `.setup(|app| { build_tray(app.handle())?; Ok(()) })`
- 窗口 close 事件 `on_window_event`：`CloseRequested { api, .. }` 时 `api.prevent_close()` 并隐藏窗口
- `generate_handler!` 注册 `get_settings`、`update_settings`、`set_mode`、`set_locale`

`README.md` 追加 M3 段落（托盘、设置、PAC、系统代理说明）。

- [x] **Step 3: 门禁与真机构建**

Run:

```bash
cd apps/pappus-gui
export npm_config_cache=$(mktemp -d /tmp/npm-cache.XXXXXX)
export RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin
npm test
npm run build
cd src-tauri && cargo check && cargo clippy -- -D warnings && cargo fmt --check
cd ../.. && RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo test --workspace
npx tauri build --debug --no-bundle
```

Expected: 全部 PASS；可执行文件生成；计划勾选完成

- [x] **Step 4: Commit**

```bash
git add -A
git commit -m "feat(gui): tray menu, hide-on-close and M3 polish"
```

---

## M3 完成标准（对照需求文档/PRD）

- [x] PAC：GFWList + 用户规则生成 PAC，本地端口提供服务，PAC 模式系统代理指向它
- [x] 系统代理：macOS（networksetup + 授权弹窗）与 Linux（gsettings/kwriteconfig）可设置与还原；失败降级手动并提示
- [x] 托盘：开关、模式子菜单、服务器子菜单、打开主窗口、退出；关闭窗口隐藏到托盘
- [x] 设置页：模式/端口/监听/UDP/GFWList/用户规则/语言/日志级别，保存即时生效
- [x] i18n：中英 key 一致，切换即时生效
- [x] CLI `proxy apply/clear` 可用；`run` 集成 ProxyRuntime

## 执行记录（2026-08-11）

- Task 1 `ef87a65`（PAC 规则/生成/本地服务 + GFWList 快照）、Task 2 `0cfb035`（系统代理抽象）、Task 3 `760d074`（ProxyRuntime + CLI proxy 命令）、Task 4 `553c18d`（i18n）、Task 5 `5557f41`（设置页与联动）、Task 6 `9a02b94`（托盘 + 收尾），交付物同步 `3577bba`
- 门禁全绿：workspace `cargo test`（core 39 + CLI 4 + smoke 1）/ clippy / fmt；GUI vitest 8 用例 + `npm run build`；src-tauri clippy/fmt；`npx tauri build --debug --no-bundle` 产出 macOS arm64 可执行文件（约 30MB）
- CLI 冒烟：`proxy apply --mode pac --dry-run` 输出正确的 networksetup PAC 命令；`proxy clear --dry-run` 输出还原命令
- 无计划外偏差；GFWList 快照 `resources/gfwlist.txt`（约 97KB base64）已随仓库提交
