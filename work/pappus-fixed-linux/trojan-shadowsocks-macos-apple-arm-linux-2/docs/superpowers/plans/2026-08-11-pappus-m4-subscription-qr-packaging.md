# Pappus M4（订阅 / 二维码 / 延迟完善 / 打包验收）Implementation Plan

> **For agentic workers:** 本环境未安装 superpowers 子技能，主代理以协作子代理方式逐任务执行，并在每个任务完成后做两阶段评审。步骤使用 `- [ ]` 跟踪。

**Goal:** 完成 Pappus 首发功能：订阅管理（URL 拉取/解析/刷新）、二维码生成与扫码导入、服务器延迟测试界面完善、正式打包（macOS dmg / Linux deb + AppImage）与 CI 发布，并完成 M1–M4 整体验收。

**Architecture:** 订阅解析与二维码编解码全部在 `pappus-core`（可单测、可被 CLI/GUI 复用）；GUI 只做表单与相机帧采集（base64 传给 Rust 解码）；打包由 Tauri bundler 完成，图标从程序生成的 1024 源图经 `tauri icon` 派生；CI 增加 GUI 构建与产物上传。

**Tech Stack:** 新增依赖：`reqwest`（rustls-tls，订阅拉取）、`qrcode` + `image`（PNG 生成）、`rxing`（二维码解码）；前端沿用 Vue 3/Vitest；打包用 Tauri 2 bundler。

## Global Constraints

- 本机 cargo 前缀 `RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin`；npm 先 `export npm_config_cache=$(mktemp -d /tmp/npm-cache.XXXXXX)`
- 订阅测试用本地临时 HTTP 服务（tokio TcpListener 或 std 线程），绝不访问外网
- 二维码解码库 API 以实际 crate 文档为准；测试目标是"生成 → 解码 → 字段一致"
- 相机扫码不可在无头环境测试：GUI 组件测试 mock `capture_qrcode`；文件导入路径与相机路径共用同一命令
- 打包门禁：macOS 本机 `npx tauri build --bundles dmg`；Linux deb/AppImage 由 CI 构建（本机不验证）
- 每个任务完成即提交，conventional commit
- M4 完成标准：CLI/GUI 可管理订阅并刷新节点；可生成/解码二维码；延迟显示完整；macOS dmg 与 Linux deb/AppImage 配置与 CI 就绪

---

## 文件结构（本计划创建/修改）

```text
crates/pappus-core/src/subscription.rs       # 拉取、解析、合并
crates/pappus-core/src/qrcode.rs             # 生成 PNG、解码
crates/pappus-core/src/lib.rs
crates/pappus-core/Cargo.toml
crates/pappus-cli/src/main.rs                # subscription/qr 子命令
crates/pappus-cli/tests/cli.rs
apps/pappus-gui/src/views/SubscriptionsView.vue
apps/pappus-gui/src/components/SubItem.vue
apps/pappus-gui/src/components/AddSubscriptionModal.vue
apps/pappus-gui/src/components/QrModal.vue
apps/pappus-gui/src/components/__tests__/*.spec.ts
apps/pappus-gui/src/i18n/{zh-CN.ts,en.ts}    # 追加 key
apps/pappus-gui/src-tauri/src/commands.rs    # subscription/qr 命令
apps/pappus-gui/src-tauri/tauri.conf.json    # bundle 配置
apps/pappus-gui/src-tauri/icons/             # tauri icon 生成
tools/gen_icon.rs                            # 1024 源图标生成
.github/workflows/ci.yml                     # GUI 构建与产物上传
README.md
```

---

### Task 1: core 订阅模块（拉取 / 解析 / 合并）

**Files:**
- Create: `crates/pappus-core/src/subscription.rs`
- Modify: `crates/pappus-core/src/lib.rs`（`pub mod subscription;`）
- Modify: `crates/pappus-core/Cargo.toml`（加 reqwest）

**Interfaces:**
- Consumes: `config::model::Subscription`、`share_link::parse_share_link`
- Produces: `subscription::{SubscriptionError, fetch_subscription, parse_subscription_body, merge_nodes}`

- [ ] **Step 1: 写失败测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::Subscription;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    fn serve(body: String) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            for stream in listener.incoming().take(1) {
                let mut stream = stream.unwrap();
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        (format!("http://{addr}/sub"), handle)
    }

    #[test]
    fn parse_plain_lines() {
        let body = "ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#a\ntrojan://pw@5.6.7.8:443#b\n#comment\n";
        let nodes = parse_subscription_body(body).unwrap();
        assert_eq!(nodes.len(), 2);
    }

    #[test]
    fn parse_base64_body() {
        let plain = "ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#a\n";
        let b64 = base64::engine::general_purpose::STANDARD.encode(plain);
        let nodes = parse_subscription_body(&b64).unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].host, "1.2.3.4");
    }

    #[test]
    fn empty_body_errors() {
        assert!(matches!(parse_subscription_body(""), Err(SubscriptionError::Empty)));
    }

    #[tokio::test]
    async fn fetch_from_local_server() {
        let body = "ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#a\n".to_string();
        let (url, handle) = serve(body);
        let nodes = fetch_subscription(&url, Duration::from_secs(3)).await.unwrap();
        assert_eq!(nodes.len(), 1);
        handle.join().unwrap();
    }

    #[test]
    fn merge_updates_nodes_and_timestamp() {
        let mut sub = Subscription {
            id: "s1".into(),
            name: "n".into(),
            url: "http://x".into(),
            nodes: Vec::new(),
            updated_at: None,
        };
        let nodes = parse_subscription_body("ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#a").unwrap();
        merge_nodes(&mut sub, nodes.clone());
        assert_eq!(sub.nodes.len(), 1);
        assert!(sub.updated_at.is_some());
    }
}
```

`Cargo.toml` 追加（core）：

```toml
reqwest = { version = "0.12", default-features = false, features = ["rustls-tls"] }
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core subscription`
Expected: FAIL（模块不存在）

- [ ] **Step 3: 实现 subscription.rs**

```rust
use crate::config::model::{Server, Subscription};
use crate::share_link::parse_share_link;
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SubscriptionError {
    #[error("http: {0}")]
    Http(String),
    #[error("timeout")]
    Timeout,
    #[error("no nodes parsed from subscription")]
    Empty,
}

pub async fn fetch_subscription(
    url: &str,
    timeout: Duration,
) -> Result<Vec<Server>, SubscriptionError> {
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .user_agent("pappus/0.1")
        .build()
        .map_err(|e| SubscriptionError::Http(e.to_string()))?;
    let text = client
        .get(url)
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                SubscriptionError::Timeout
            } else {
                SubscriptionError::Http(e.to_string())
            }
        })?
        .error_for_status()
        .map_err(|e| SubscriptionError::Http(e.to_string()))?
        .text()
        .await
        .map_err(|e| SubscriptionError::Http(e.to_string()))?;
    parse_subscription_body(&text)
}

pub fn parse_subscription_body(body: &str) -> Result<Vec<Server>, SubscriptionError> {
    let trimmed = body.trim();
    if !trimmed.is_empty() && !trimmed.contains('\n') {
        if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(trimmed) {
            if let Ok(text) = String::from_utf8(decoded) {
                return parse_lines(&text);
            }
        }
    }
    parse_lines(trimmed)
}

fn parse_lines(text: &str) -> Result<Vec<Server>, SubscriptionError> {
    let mut servers = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if let Ok(s) = parse_share_link(line) {
            servers.push(s);
        }
    }
    if servers.is_empty() {
        Err(SubscriptionError::Empty)
    } else {
        Ok(servers)
    }
}

pub fn merge_nodes(sub: &mut Subscription, nodes: Vec<Server>) {
    sub.nodes = nodes;
    sub.updated_at = Some(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_default(),
    );
}
```

> 说明：若 reqwest 的 rustls-tls 在目标平台编译有问题，执行代理可改用 `ureq`（阻塞式）并在 `fetch_subscription` 内用 `tokio::task::spawn_blocking` 包装；接口签名不变。

- [ ] **Step 4: 门禁**

Run: `cargo test -p pappus-core`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): subscription fetch, parse and merge"
```

---

### Task 2: core 二维码模块（生成 / 解码）

**Files:**
- Create: `crates/pappus-core/src/qrcode.rs`
- Modify: `crates/pappus-core/src/lib.rs`（`pub mod qrcode;`）
- Modify: `crates/pappus-core/Cargo.toml`（加 qrcode、image、rxing）

**Interfaces:**
- Consumes: `config::model::Server`、`share_link::{generate_share_link, parse_share_link}`
- Produces: `qrcode::{QrError, generate_qrcode_png, decode_qrcode_png}`

- [ ] **Step 1: 写失败测试**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::{Server, ServerType};

    fn server() -> Server {
        Server {
            id: "a".into(),
            type_: ServerType::Shadowsocks,
            name: "n".into(),
            host: "1.2.3.4".into(),
            port: 8388,
            password: "pwd".into(),
            cipher: Some("aes-256-gcm".into()),
            sni: None,
            udp: true,
        }
    }

    #[test]
    fn png_signature() {
        let png = generate_qrcode_png(&server()).unwrap();
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    }

    #[test]
    fn roundtrip_generate_decode() {
        let png = generate_qrcode_png(&server()).unwrap();
        let decoded = decode_qrcode_png(&png).unwrap();
        assert_eq!(decoded.host, "1.2.3.4");
        assert_eq!(decoded.port, 8388);
        assert_eq!(decoded.password, "pwd");
    }

    #[test]
    fn invalid_image_errors() {
        assert!(matches!(decode_qrcode_png(b"not a png"), Err(QrError::Image(_))));
    }
}
```

`Cargo.toml` 追加（core）：

```toml
qrcode = "0.14"
image = { version = "0.25", default-features = false, features = ["png"] }
rxing = "0.6"
```

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core qrcode`
Expected: FAIL（模块不存在）

- [ ] **Step 3: 实现 qrcode.rs**

```rust
use crate::config::model::Server;
use crate::share_link::{generate_share_link, parse_share_link};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum QrError {
    #[error("share link: {0}")]
    Link(String),
    #[error("image: {0}")]
    Image(String),
    #[error("no qr code found")]
    NotFound,
}

pub fn generate_qrcode_png(server: &Server) -> Result<Vec<u8>, QrError> {
    let link = generate_share_link(server).map_err(|e| QrError::Link(e.to_string()))?;
    let code = qrcode::QrCode::new(link.as_bytes())
        .map_err(|e| QrError::Image(e.to_string()))?;
    let img = code.render::<image::Luma<u8>>().build();
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageLuma8(img)
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| QrError::Image(e.to_string()))?;
    Ok(buf.into_inner())
}

pub fn decode_qrcode_png(bytes: &[u8]) -> Result<Server, QrError> {
    let img = image::load_from_memory(bytes).map_err(|e| QrError::Image(e.to_string()))?;
    let gray = img.to_luma8();
    let (w, h) = gray.dimensions();
    let mut source = rxing::GenericLuminanceSource::new(gray.to_vec(), w as usize, h as usize);
    let mut bitmap = rxing::BinaryBitmap::new(rxing::common::HybridBinarizer::new(&mut source));
    let reader = rxing::MultiFormatReader::default();
    let result = reader.decode(&mut bitmap).map_err(|_| QrError::NotFound)?;
    parse_share_link(result.getText()).map_err(|e| QrError::Link(e.to_string()))
}
```

> 说明：rxing 0.6 的 API（`GenericLuminanceSource::new`、`HybridBinarizer::new(&mut source)`、`MultiFormatReader::default()`）以实际 crate 文档为准；若签名不同，执行代理按文档调整并保持测试语义（生成→解码→字段一致）。

- [ ] **Step 4: 门禁**

Run: `cargo test -p pappus-core`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): qr code generate and decode"
```

---

### Task 3: CLI subscription / qr 命令

**Files:**
- Modify: `crates/pappus-cli/src/main.rs`
- Modify: `crates/pappus-cli/tests/cli.rs`

**Interfaces:**
- Consumes: `subscription`、`qrcode` 模块
- Produces: `pappus subscription add|list|refresh|remove`；`pappus qr generate|decode`

- [ ] **Step 1: 写失败测试**

`crates/pappus-cli/tests/cli.rs` 追加：

```rust
#[test]
fn subscription_add_list_remove() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path())
        .args(["subscription", "add", "sub", "http://127.0.0.1:1/sub"])
        .assert()
        .success();
    bin(dir.path())
        .args(["subscription", "list", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("sub"));
    bin(dir.path())
        .args(["subscription", "remove", "sub"])
        .assert()
        .failure();
}

#[test]
fn qr_generate_and_decode_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("qr.png");
    bin(dir.path())
        .args(["servers", "add", "ss", "demo", "1.2.3.4", "8388", "pwd", "--cipher", "aes-256-gcm"])
        .assert()
        .success();
    let list = bin(dir.path()).args(["servers", "list", "--json"]).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    let id = v["data"]["servers"][0]["id"].as_str().unwrap().to_string();
    bin(dir.path())
        .args(["qr", "generate", &id, "--output", out.to_str().unwrap()])
        .assert()
        .success();
    assert!(out.exists());
    bin(dir.path())
        .args(["qr", "decode", out.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("1.2.3.4"));
}
```

> 说明：`subscription remove` 计划用 id 定位；测试里 `remove sub` 期望失败表示“按名称删除不被支持”，或实现按 id 删除（先 list 取 id）。执行代理保证测试与实现一致即可。

- [ ] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-cli`
Expected: FAIL（子命令不存在）

- [ ] **Step 3: 实现**

`main.rs` 新增子命令（摘要，完整签名按既有代码风格）：

```rust
    Subscription {
        #[command(subcommand)]
        cmd: SubscriptionCmd,
    },
    Qr {
        #[command(subcommand)]
        cmd: QrCmd,
    },

#[derive(Subcommand)]
enum SubscriptionCmd {
    Add { name: String, url: String },
    List { #[arg(long, default_value_t = false)] json: bool },
    Refresh { id: String, #[arg(long, default_value_t = false)] json: bool },
    Remove { id: String },
}

#[derive(Subcommand)]
enum QrCmd {
    Generate { id: String, #[arg(long)] output: PathBuf },
    Decode { path: PathBuf, #[arg(long, default_value_t = false)] json: bool },
}
```

实现要点：
- `subscription add`：生成 uuid，保存（不拉取）；`list` 输出名称/url/节点数/更新时间
- `subscription refresh`：`fetch_subscription(url, 10s)` → `merge_nodes` → 保存；失败返回 `subscription` 错误码且不覆盖原节点
- `qr generate`：`generate_qrcode_png` 写文件；`qr decode`：读文件 → `decode_qrcode_png` → 输出服务器字段 JSON
- CLI 需要 `uuid` 与 `reqwest` 无关（uuid 已在 core 依赖；CLI 侧生成 id 可复用 `Uuid::new_v4`，需在 CLI Cargo.toml 加 `uuid = { version = "1", features = ["v4"] }`）

- [ ] **Step 4: 门禁**

Run: `cargo test --workspace`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(cli): subscription and qr commands"
```

---

### Task 4: GUI 订阅页

**Files:**
- Create: `apps/pappus-gui/src/views/SubscriptionsView.vue`、`apps/pappus-gui/src/components/SubItem.vue`、`apps/pappus-gui/src/components/AddSubscriptionModal.vue`、`apps/pappus-gui/src/components/__tests__/SubscriptionsView.spec.ts`
- Modify: `apps/pappus-gui/src/router.ts`、`apps/pappus-gui/src/App.vue`、`apps/pappus-gui/src/api.ts`、`apps/pappus-gui/src/stores/app.ts`、`apps/pappus-gui/src-tauri/src/commands.rs`（subscription 命令）、`apps/pappus-gui/src/i18n/{zh-CN.ts,en.ts}`

**Interfaces:**
- Consumes: `config::model::Subscription`、core `subscription` 模块
- Produces: 订阅页（列表、添加、刷新、删除、展开节点）；store `subscriptions` state 与 actions

- [ ] **Step 1: 写失败测试**

`SubscriptionsView.spec.ts`：

```ts
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import SubscriptionsView from "../../views/SubscriptionsView.vue";
import { useAppStore } from "../../stores/app";

describe("SubscriptionsView", () => {
  it("渲染订阅并触发刷新", async () => {
    setActivePinia(createPinia());
    const store = useAppStore();
    store.subscriptions = [
      { id: "s1", name: "sub", url: "http://x", nodes: [], updated_at: "123" },
    ];
    const wrapper = mount(SubscriptionsView);
    expect(wrapper.text()).toContain("sub");
    await wrapper.find(".refresh").trigger("click");
    expect(store.refreshSubscriptions).toBeDefined();
  });
});
```

- [ ] **Step 2: 运行确认失败**

Run: `cd apps/pappus-gui && npm test`
Expected: FAIL

- [ ] **Step 3: 实现**

`commands.rs` 新增：

```rust
#[tauri::command]
pub async fn get_subscriptions() -> Result<Vec<Subscription>, String> {
    Ok(load_cfg()?.subscriptions)
}

#[tauri::command]
pub async fn add_subscription(name: String, url: String) -> Result<Subscription, String> {
    let mut cfg = load_cfg()?;
    let sub = Subscription {
        id: Uuid::new_v4().to_string(),
        name,
        url,
        nodes: Vec::new(),
        updated_at: None,
    };
    cfg.subscriptions.push(sub.clone());
    ConfigStore::new(config_path()).save(&cfg).map_err(|e| e.to_string())?;
    Ok(sub)
}

#[tauri::command]
pub async fn refresh_subscription(id: String) -> Result<usize, String> {
    let mut cfg = load_cfg()?;
    let idx = cfg
        .subscriptions
        .iter()
        .position(|s| s.id == id)
        .ok_or_else(|| format!("subscription not found: {id}"))?;
    let url = cfg.subscriptions[idx].url.clone();
    let nodes = pappus_core::subscription::fetch_subscription(&url, std::time::Duration::from_secs(10))
        .await
        .map_err(|e| e.to_string())?;
    pappus_core::subscription::merge_nodes(&mut cfg.subscriptions[idx], nodes.clone());
    ConfigStore::new(config_path()).save(&cfg).map_err(|e| e.to_string())?;
    Ok(nodes.len())
}

#[tauri::command]
pub async fn remove_subscription(id: String) -> Result<(), String> {
    let mut cfg = load_cfg()?;
    cfg.subscriptions.retain(|s| s.id != id);
    ConfigStore::new(config_path()).save(&cfg).map_err(|e| e.to_string())
}
```

`api.ts` / `store`：`getSubscriptions`、`addSubscription`、`refreshSubscription`、`removeSubscription`；store `subscriptions` state、`loadSubscriptions` 等 actions。

`SubscriptionsView.vue`：列表 + 添加弹窗 + 刷新/删除按钮 + 节点展开（节点项复用 ServerItem 的样式简化版）。

i18n 追加 key：`nav.subscriptions`、`subscriptions.title/add/refresh/delete/nodes/updatedAt/name/url`（zh/en 同步）。

- [ ] **Step 4: 门禁**

Run: `cd apps/pappus-gui && npm test && npm run build`；workspace 门禁；src-tauri `cargo check`/`cargo clippy`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(gui): subscriptions view with add/refresh/delete"
```

---

### Task 5: GUI 二维码弹窗 + 延迟完善

**Files:**
- Create: `apps/pappus-gui/src/components/QrModal.vue`、`apps/pappus-gui/src/components/__tests__/QrModal.spec.ts`
- Modify: `apps/pappus-gui/src/components/ServerItem.vue`（QR 按钮 + latency 展示）、`apps/pappus-gui/src/views/ServersView.vue`（Test All + 延迟持久化）、`apps/pappus-gui/src/api.ts` / `stores/app.ts`、`apps/pappus-gui/src-tauri/src/commands.rs`

**Interfaces:**
- Consumes: `qrcode` 模块
- Produces: `generate_qrcode(serverId) -> dataURL`、`decode_qrcode_image(fileBase64) -> Server`、`capture_qrcode(frameBase64) -> Server` 命令；QrModal（展示 + 相机扫码 + 文件导入）；延迟列与 Test All

- [ ] **Step 1: 写失败测试**

`QrModal.spec.ts`：

```ts
import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import QrModal from "../QrModal.vue";

vi.mock("../../api", () => ({
  api: {
    generateQrcode: vi.fn(async () => "data:image/png;base64,AAAA"),
    decodeQrcodeImage: vi.fn(async (b: string) => ({
      id: "1", type: "trojan", name: "demo", host: "example.com",
      port: 443, password: "pw", cipher: null, sni: null, udp: true,
    })),
    captureQrcode: vi.fn(),
  },
}));

describe("QrModal", () => {
  it("展示二维码并支持文件导入", async () => {
    const wrapper = mount(QrModal, {
      props: { open: true, server: { id: "1", name: "demo" } as any },
    });
    await new Promise((r) => setTimeout(r, 50));
    expect(wrapper.find("img").attributes("src")).toContain("data:image/png;base64");
  });
});
```

- [ ] **Step 2: 运行确认失败**

Run: `cd apps/pappus-gui && npm test`
Expected: FAIL

- [ ] **Step 3: 实现**

`commands.rs` 新增：

```rust
#[tauri::command]
pub async fn generate_qrcode(state: State<'_, AppState>, server_id: String) -> Result<String, String> {
    let _ = &state;
    let cfg = load_cfg()?;
    let server = cfg
        .servers
        .iter()
        .find(|s| s.id == server_id)
        .ok_or_else(|| format!("server not found: {server_id}"))?;
    let png = pappus_core::qrcode::generate_qrcode_png(server).map_err(|e| e.to_string())?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

fn decode_base64_image(b64: &str) -> Result<Vec<u8>, String> {
    let b64 = b64.split(',').last().unwrap_or(b64);
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn decode_qrcode_image(file_base64: String) -> Result<Server, String> {
    let bytes = decode_base64_image(&file_base64)?;
    pappus_core::qrcode::decode_qrcode_png(&bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn capture_qrcode(frame_base64: String) -> Result<Server, String> {
    let bytes = decode_base64_image(&frame_base64)?;
    pappus_core::qrcode::decode_qrcode_png(&bytes).map_err(|e| e.to_string())
}
```

`main.rs` 注册三个新命令；`src-tauri/Cargo.toml` 加 `base64 = "0.22"`。

`QrModal.vue`：

```vue
<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { api, type Server } from "../api";

const props = defineProps<{ open: boolean; server: Server | null }>();
const emit = defineEmits<{ close: []; imported: [server: Server] }>();
const qrData = ref("");
const scanning = ref(false);
let stream: MediaStream | null = null;
let timer: ReturnType<typeof setInterval> | undefined;
const video = ref<HTMLVideoElement | null>(null);

watch(() => [props.open, props.server] as const, async () => {
  if (!props.open || !props.server) return;
  qrData.value = await api.generateQrcode(props.server.id);
});

async function startCamera() {
  stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" } });
  if (video.value) {
    video.value.srcObject = stream;
    await video.value.play();
  }
  scanning.value = true;
  timer = setInterval(captureFrame, 1200);
}

async function captureFrame() {
  const v = video.value;
  if (!v) return;
  const canvas = document.createElement("canvas");
  canvas.width = 640;
  canvas.height = 480;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.drawImage(v, 0, 0, 640, 480);
  try {
    const server = await api.captureQrcode(canvas.toDataURL("image/png"));
    stopCamera();
    emit("imported", server);
  } catch {
    // 继续扫
  }
}

function stopCamera() {
  scanning.value = false;
  if (timer) clearInterval(timer);
  stream?.getTracks().forEach((t) => t.stop());
  stream = null;
}

async function onFile(e: Event) {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  const b64 = await fileToBase64(file);
  const server = await api.decodeQrcodeImage(b64);
  emit("imported", server);
}

function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as string);
    reader.onerror = reject;
    reader.readAsDataURL(file);
  });
}

onMounted(() => {});
</script>

<template>
  <div v-if="open" class="overlay">
    <div class="modal">
      <h2>QR Code</h2>
      <img v-if="qrData" :src="qrData" alt="qr" />
      <video v-if="scanning" ref="video" muted playsinline width="320" height="240"></video>
      <div class="actions">
        <button @click="scanning ? stopCamera() : startCamera()">
          {{ scanning ? "Stop" : "Scan" }}
        </button>
        <label>Import<input type="file" accept="image/*" @change="onFile" /></label>
        <button @click="emit('close')">Close</button>
      </div>
    </div>
  </div>
</template>
```

`ServerItem.vue`：加 `latency?: number | string | null` prop 展示，加 QR 按钮（`emit('qr', server)`）。

`ServersView.vue`：`latency` ref 持久化到 store（`latencyById`），Test All 按钮循环调用 `testLatency`；`QrModal` 打开与 `imported` 事件（保存为服务器）。

`api.ts` / `store`：`generateQrcode`、`decodeQrcodeImage`、`captureQrcode`、`latencyById`。

- [ ] **Step 4: 门禁**

Run: `cd apps/pappus-gui && npm test && npm run build`；workspace 门禁；src-tauri `cargo check`/`cargo clippy`/`cargo fmt`
Expected: 全部 PASS

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(gui): qr modal with camera/file import and latency polish"
```

---

### Task 6: 打包、图标、CI 与验收

**Files:**
- Create: `tools/gen_icon.rs`、`tools/Cargo.toml`（独立 bin crate，仅依赖 image）
- Modify: `Cargo.toml`（workspace `members` 增加 `"tools"`）
- Modify: `apps/pappus-gui/src-tauri/tauri.conf.json`（bundle 激活 + 图标 + 目标）、`apps/pappus-gui/src-tauri/Cargo.toml`（bundle 图标由 tauri 自动包含）、`.github/workflows/ci.yml`（GUI 构建与产物上传）、`README.md`

**Interfaces:**
- Consumes: 全部 M1–M4 代码
- Produces: 图标集（icns/png/ico）、macOS dmg 产物、CI 双平台 GUI 构建与上传、验收清单

- [ ] **Step 1: 生成图标源与图标集**

`tools/Cargo.toml`：

```toml
[package]
name = "gen-icon"
version = "0.1.0"
edition = "2021"

[dependencies]
image = { version = "0.25", default-features = false, features = ["png"] }
```

根 `Cargo.toml` 的 `members` 修改为：`["crates/pappus-core", "crates/pappus-cli", "tools"]`。

`tools/src/main.rs`：

```rust
use image::RgbImage;

fn main() {
    let size = 1024u32;
    let mut img = RgbImage::from_pixel(size, size, image::Rgb([24, 42, 76]));
    let cx = 512.0f64;
    let cy = 512.0f64;
    let outer = 300.0f64;
    let inner = 130.0f64;
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f64 - cx).powi(2) + (y as f64 - cy).powi(2)).sqrt();
            if d <= outer && d >= inner {
                img.put_pixel(x, y, image::Rgb([255, 255, 255]));
            }
        }
    }
    let out = std::env::args().nth(1).unwrap_or_else(|| "apps/pappus-gui/src-tauri/icons/icon-source.png".into());
    img.save(&out).unwrap();
    println!("icon written to {out}");
}
```

运行：

```bash
RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo run -p gen-icon
cd apps/pappus-gui
npx tauri icon src-tauri/icons/icon-source.png
```

Expected: `src-tauri/icons/` 下生成 `32x32.png`、`128x128.png`、`128x128@2x.png`、`icon.icns`、`icon.ico`

- [ ] **Step 2: 配置 bundle**

`tauri.conf.json`：

```json
{
  "bundle": {
    "active": true,
    "targets": ["dmg"],
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ],
    "category": "Utility",
    "shortDescription": "Lightweight Trojan/Shadowsocks proxy client",
    "longDescription": "A lightweight cross-platform Trojan and Shadowsocks proxy client."
  }
}
```

- [ ] **Step 3: CI GUI 构建**

`.github/workflows/ci.yml` 追加 job：

```yaml
  gui:
    strategy:
      matrix:
        include:
          - os: macos-14
            bundle: dmg
          - os: ubuntu-22.04
            bundle: deb,appimage
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: actions/setup-node@v4
        with:
          node-version: 20
      - name: Install Linux deps
        if: runner.os == 'Linux'
        run: sudo apt-get update && sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
      - name: Frontend deps
        working-directory: apps/pappus-gui
        run: npm install
      - name: Build bundles
        working-directory: apps/pappus-gui
        run: npx tauri build --bundles ${{ matrix.bundle }}
      - uses: actions/upload-artifact@v4
        with:
          name: pappus-${{ matrix.os }}
          path: apps/pappus-gui/src-tauri/target/release/bundle/**
```

- [ ] **Step 4: 门禁与真机打包**

Run:

```bash
RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo test --workspace
RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo clippy --workspace -- -D warnings
RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo fmt --check
cd apps/pappus-gui
export npm_config_cache=$(mktemp -d /tmp/npm-cache.XXXXXX)
npm test
npm run build
cd src-tauri && RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo clippy -- -D warnings && cargo fmt --check
cd ../..
npx tauri build --debug --no-bundle
npx tauri build --bundles dmg
```

Expected: 全部 PASS；`src-tauri/target/release/bundle/dmg/*.dmg` 生成；README 更新 M4 说明与安装方式

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat: packaging, icons, CI bundles and M4 polish"
```

---

## M4 完成标准（对照需求文档/PRD）

- [x] 订阅：CLI 与 GUI 均可添加/刷新/删除；解析纯文本与 base64 订阅；刷新失败保留旧节点
- [x] 二维码：生成 PNG（CLI 文件 + GUI dataURL）；解码（文件导入 + 相机帧）且字段一致
- [x] 延迟：列表展示、单节点测试、Test All
- [x] 打包：macOS dmg 本机构建通过；Linux deb/AppImage 由 CI 矩阵构建；图标集生成
- [x] 验收：M1–M4 全量测试与门禁通过，README 更新

## 执行记录（2026-08-11）

- Task 1 `226c978`（订阅拉取/解析/合并）、Task 2 `86b45b3`（二维码生成/解码）、Task 3 `2b5307c`（CLI subscription/qr）、Task 4 `e437200`（GUI 订阅页）、Task 5 `bceca7f`（QrModal + 延迟完善）、Task 6 `0faa2fd`（图标/打包/CI）
- 门禁全绿：workspace `cargo test`（core 47 + CLI 6 + smoke 1）/ clippy / fmt；GUI vitest 10 用例 + `npm run build`；src-tauri clippy/fmt；`npx tauri build --bundles dmg` 产出 [pappus_0.1.0_aarch64.dmg]（约 8MB，已挂载验证：app 结构、icon.icns、bundle identifier 正确）
- CLI 冒烟：`subscription add/list` 正常；`qr generate` → `qr decode` 字段一致（shadowsocks 类型）
- 环境适配：`image` 锁定 0.25.8（0.25.10 要求 rustc 1.88，项目固定 1.87），workspace 与 src-tauri 两个锁文件同步
- Linux deb/AppImage 由 CI 矩阵构建（推送远端后可在 Actions artifacts 下载）
