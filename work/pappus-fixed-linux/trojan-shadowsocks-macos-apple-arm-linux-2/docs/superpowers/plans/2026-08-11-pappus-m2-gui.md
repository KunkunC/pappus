# Pappus M2（GUI：Tauri 2 + Vue 3）Implementation Plan

> **For agentic workers:** 本环境未安装 superpowers 子技能，主代理以协作子代理方式逐任务执行，并在每个任务完成后做两阶段评审。步骤使用 `- [ ]` 跟踪。

**Goal:** 在 M1（core + CLI）之上建立 Pappus GUI：Tauri 2 应用骨架、服务器管理界面（列表/添加/编辑/删除/选中/延迟）、代理开关与连接状态、日志页（实时查看/过滤/清空/复制）。

**Architecture:** `apps/pappus-gui` 为独立 Tauri 2 应用（src-tauri 为 Rust，src/ 为 Vue 3 + TypeScript + Vite）。Rust 侧通过 `tauri::command` 暴露薄接口，所有业务逻辑复用 `pappus-core`；前端用 Pinia store 封装 invoke 调用，组件只消费 store。src-tauri 是独立 crate，不加入 workspace（遵循 Tauri 模板惯例）。

**Tech Stack:** Tauri 2、Vue 3 + TypeScript + Vite、Pinia、vue-router、Vitest + @vue/test-utils + jsdom；Rust 侧沿用 tokio/serde，复用 `pappus-core`。

## Global Constraints

- 本机 cargo 命令前缀 `RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin`
- npm 命令必须设置 `npm_config_cache` 到临时目录（本机 `~/.npm` 只读）：`export npm_config_cache=$(mktemp -d /tmp/npm-cache.XXXXXX)`
- src-tauri 是独立 crate：门禁在 `apps/pappus-gui/src-tauri` 目录内单独跑 `cargo check` / `cargo clippy -- -D warnings`；workspace 门禁照旧
- 前端门禁：`npm run build`（含 vue-tsc 类型检查）、`npm test`（vitest run）
- GUI 不得绕过 core 直接读写配置文件；所有业务逻辑在 core，commands 只做参数转发与状态装配
- 窗口 label 固定为 `main`；不引入 Tauri 插件（M2 不需要）
- 日志与前端 console 禁止输出完整密码
- 每个任务完成即提交，commit message 用 conventional 格式
- M2 完成标准：GUI 可 `npm run dev` 启动并操作服务器/开关/日志；`npx tauri build --debug --no-bundle` 通过（macOS 真机构建）

---

## 文件结构（本计划创建/修改）

```text
apps/pappus-gui/
├── package.json
├── vite.config.ts
├── tsconfig.json
├── index.html
├── src/
│   ├── main.ts
│   ├── env.d.ts
│   ├── App.vue
│   ├── api.ts
│   ├── router.ts
│   ├── stores/app.ts
│   ├── views/ServersView.vue
│   ├── views/LogsView.vue
│   └── components/
│       ├── ServerItem.vue
│       ├── AddServerModal.vue
│       └── __tests__/ (vitest 用例)
└── src-tauri/
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json
    ├── capabilities/default.json
    └── src/
        ├── main.rs
        └── commands.rs
```

同时修改 core：`AppConfig.singbox_bin: Option<String>`、`LogHandle::clear()`；修改 CLI `run` 支持省略 `--singbox-bin`。

---

### Task 1: Tauri 2 + Vue 3 脚手架

**Files:**
- Create: `apps/pappus-gui/package.json`、`apps/pappus-gui/vite.config.ts`、`apps/pappus-gui/tsconfig.json`、`apps/pappus-gui/index.html`、`apps/pappus-gui/src/main.ts`、`apps/pappus-gui/src/env.d.ts`、`apps/pappus-gui/src/App.vue`、`apps/pappus-gui/src-tauri/Cargo.toml`、`apps/pappus-gui/src-tauri/build.rs`、`apps/pappus-gui/src-tauri/tauri.conf.json`、`apps/pappus-gui/src-tauri/capabilities/default.json`、`apps/pappus-gui/src-tauri/src/main.rs`
- Modify: `.gitignore`（加 node_modules/dist）

**Interfaces:**
- Consumes: 无
- Produces: 可构建的 Tauri 应用骨架；`npm run build` 产出 `dist/`；`cargo check` 通过

- [x] **Step 1: 写失败测试**

创建 `apps/pappus-gui/package.json`（含 vitest 脚本），然后运行：

Run: `cd apps/pappus-gui && npm run build`
Expected: FAIL（src/main.ts 等文件不存在）

- [x] **Step 2: 创建全部骨架文件**

`apps/pappus-gui/package.json`：

```json
{
  "name": "pappus-gui",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "vue-tsc --noEmit && vite build",
    "test": "vitest run",
    "tauri": "tauri"
  },
  "dependencies": {
    "@tauri-apps/api": "^2",
    "pinia": "^3",
    "vue": "^3.5",
    "vue-router": "^4"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^2",
    "@vitejs/plugin-vue": "^5",
    "@vue/test-utils": "^2",
    "jsdom": "^25",
    "typescript": "^5",
    "vite": "^6",
    "vitest": "^3",
    "vue-tsc": "^2"
  }
}
```

`apps/pappus-gui/vite.config.ts`：

```ts
/// <reference types="vitest" />
import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "es2022" },
  test: { environment: "jsdom" },
});
```

`apps/pappus-gui/tsconfig.json`：

```json
{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "Bundler",
    "strict": true,
    "jsx": "preserve",
    "resolveJsonModule": true,
    "esModuleInterop": true,
    "lib": ["ES2022", "DOM", "DOM.Iterable"],
    "types": ["vite/client"],
    "skipLibCheck": true
  },
  "include": ["src/**/*.ts", "src/**/*.vue", "vite.config.ts"]
}
```

`apps/pappus-gui/index.html`：

```html
<!doctype html>
<html lang="zh-CN">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Pappus</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
```

`apps/pappus-gui/src/env.d.ts`：

```ts
/// <reference types="vite/client" />
declare module "*.vue" {
  import type { DefineComponent } from "vue";
  const component: DefineComponent<{}, {}, any>;
  export default component;
}
```

`apps/pappus-gui/src/main.ts`：

```ts
import { createApp } from "vue";
import App from "./App.vue";

createApp(App).mount("#app");
```

`apps/pappus-gui/src/App.vue`：

```vue
<template>
  <main class="app">
    <h1>Pappus</h1>
    <p>GUI 骨架已就绪</p>
  </main>
</template>

<style scoped>
.app { font-family: system-ui, sans-serif; padding: 24px; }
</style>
```

`apps/pappus-gui/src-tauri/Cargo.toml`：

```toml
[package]
name = "pappus-gui"
version = "0.1.0"
edition = "2021"
rust-version = "1.87"

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
```

`apps/pappus-gui/src-tauri/build.rs`：

```rust
fn main() {
    tauri_build::build()
}
```

`apps/pappus-gui/src-tauri/tauri.conf.json`：

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "pappus",
  "version": "0.1.0",
  "identifier": "io.pappus.client",
  "build": {
    "beforeDevCommand": "npm run dev",
    "devUrl": "http://localhost:1420",
    "beforeBuildCommand": "npm run build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [{ "label": "main", "title": "Pappus", "width": 900, "height": 640 }],
    "security": { "csp": null }
  },
  "bundle": { "active": false }
}
```

`apps/pappus-gui/src-tauri/capabilities/default.json`：

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "default capability for the main window",
  "windows": ["main"],
  "permissions": ["core:default"]
}
```

`apps/pappus-gui/src-tauri/src/main.rs`：

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

修改根 `.gitignore`，追加：

```gitignore
node_modules/
dist/
```

- [x] **Step 3: 安装依赖并跑门禁**

Run:

```bash
export npm_config_cache=$(mktemp -d /tmp/npm-cache.XXXXXX)
cd apps/pappus-gui
npm install
npm run build
cd src-tauri
RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo check
```

Expected: `npm run build` 产出 `dist/`；`cargo check` 通过

- [x] **Step 4: 工作区门禁**

Run: `RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo test --workspace`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "chore(gui): scaffold tauri 2 + vue 3 app"
```

---

### Task 2: core 扩展（singbox_bin 配置 + 日志清空）

**Files:**
- Modify: `crates/pappus-core/src/config/model.rs`（AppConfig 加 `singbox_bin: Option<String>`）
- Modify: `crates/pappus-core/src/logging.rs`（`LogHandle::clear`）
- Modify: `crates/pappus-cli/src/main.rs`（`run` 的 `--singbox-bin` 变为可选，缺省用配置）
- Modify: `crates/pappus-cli/tests/cli.rs`（新增用例）

**Interfaces:**
- Consumes: `config::model::AppConfig`、`logging::LogHandle`
- Produces: `AppConfig.singbox_bin`；`LogHandle::clear()`；CLI `run [--singbox-bin <path>]`

- [x] **Step 1: 写失败测试**

`crates/pappus-core/src/config/store.rs` 测试追加：

```rust
#[test]
fn singbox_bin_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::new(dir.path().join("config.json"));
    let mut cfg = AppConfig::default();
    cfg.singbox_bin = Some("/opt/sing-box".into());
    store.save(&cfg).unwrap();
    assert_eq!(store.load().unwrap().singbox_bin.as_deref(), Some("/opt/sing-box"));
}
```

`crates/pappus-core/src/logging.rs` 测试追加：

```rust
#[test]
fn clear_empties_ring() {
    let ring = Arc::new(std::sync::RwLock::new(VecDeque::from(vec!["a".into(), "b".into()])));
    let handle = LogHandle { ring: ring.clone(), dir: std::env::temp_dir() };
    handle.clear();
    assert_eq!(ring.read().unwrap().len(), 0);
}
```

`crates/pappus-cli/tests/cli.rs` 追加：

```rust
#[test]
fn run_without_bin_reports_config_error() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path()).args(["run"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("not configured"));
}
```

- [x] **Step 2: 运行确认失败**

Run: `cargo test -p pappus-core`、`cargo test -p pappus-cli`
Expected: FAIL（字段/方法/命令不存在）

- [x] **Step 3: 实现**

`model.rs` 的 `AppConfig` 增加字段（放在 `logs` 之后）：

```rust
    pub logs: LogSettings,
    pub singbox_bin: Option<String>,
    pub i18n: String,
```

`Default` 相应增加：

```rust
            logs: LogSettings::default(),
            singbox_bin: None,
            i18n: "zh-CN".to_string(),
```

`logging.rs` 增加方法：

```rust
impl LogHandle {
    pub fn clear(&self) {
        if let Ok(mut ring) = self.ring.write() {
            ring.clear();
        }
    }
}
```

`crates/pappus-cli/src/main.rs` 修改 `Run` 参数与 `run_cmd`：

```rust
    Run {
        #[arg(long)]
        singbox_bin: Option<PathBuf>,
    },
```

```rust
fn run_cmd(singbox_bin: Option<PathBuf>) -> CliResult {
    let (_, cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    let bin = match singbox_bin {
        Some(b) => b,
        None => match cfg.singbox_bin.as_ref() {
            Some(b) => PathBuf::from(b),
            None => return fail("backend", "singbox binary not configured".into()),
        },
    };
    // 后续逻辑不变，使用 bin
    ...
}
```

> 说明：`run_cmd` 其余逻辑（锁、配置生成、select 循环）保持不变，仅把入口参数从 `PathBuf` 改为 `Option<PathBuf>` 并解析最终 `bin`。

- [x] **Step 4: 门禁**

Run: `cargo test --workspace`、`cargo clippy --workspace -- -D warnings`、`cargo fmt --check`
Expected: 全部 PASS

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): configurable sing-box path and log ring clear"
```

---

### Task 3: Rust Tauri commands 与状态

**Files:**
- Create: `apps/pappus-gui/src-tauri/src/commands.rs`
- Modify: `apps/pappus-gui/src-tauri/Cargo.toml`（加 pappus-core、serde、serde_json、tokio）
- Modify: `apps/pappus-gui/src-tauri/src/main.rs`（注册命令与状态）

**Interfaces:**
- Consumes: `config::{config_dir, config_path, lock_path}`、`config::store::ConfigStore`、`config::model::{AppConfig, Server, ProxyMode}`、`server::{add_server, update_server, remove_server, select_server, test_latency}`、`backend::config::build_singbox_config`、`backend::manager::CoreManager`、`logging::{init_logging, LogHandle}`
- Produces: `commands::{AppState, get_state, add_server, update_server, remove_server, select_server, set_proxy_enabled, test_latency, get_logs, clear_logs}`

- [x] **Step 1: 写失败测试**

在 `apps/pappus-gui/src-tauri/src/commands.rs` 中实现前先建门禁检查：

Run: `cd apps/pappus-gui/src-tauri && RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo check`
Expected: FAIL（commands.rs 不存在或引用未解析）

- [x] **Step 2: 实现 commands.rs**

```rust
use pappus_core::backend::config::build_singbox_config;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::model::{AppConfig, ProxyMode, Server};
use pappus_core::config::store::ConfigStore;
use pappus_core::config::{config_path, lock_path};
use pappus_core::logging::LogHandle;
use pappus_core::server::{add_server, remove_server, select_server, update_server};
use serde::Serialize;
use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;
use tauri::State;
use tokio::sync::Mutex;

pub struct AppState {
    pub manager: Mutex<CoreManager>,
    pub logs: LogHandle,
}

#[derive(Serialize)]
pub struct StateView {
    pub servers: Vec<Server>,
    pub selected_server: Option<String>,
    pub mode: String,
    pub proxy_enabled: bool,
    pub backend_status: String,
    pub singbox_bin: Option<String>,
}

fn load_cfg() -> Result<AppConfig, String> {
    ConfigStore::new(config_path())
        .load()
        .map_err(|e| e.to_string())
}

fn mode_string(mode: &ProxyMode) -> String {
    serde_json::to_value(mode)
        .ok()
        .and_then(|v| v.as_str().map(|s| s.to_string()))
        .unwrap_or_else(|| "manual".into())
}

#[tauri::command]
pub async fn get_state(state: State<'_, AppState>) -> Result<StateView, String> {
    let cfg = load_cfg()?;
    let manager = state.manager.lock().await;
    Ok(StateView {
        servers: cfg.servers.clone(),
        selected_server: cfg.selected_server.clone(),
        mode: mode_string(&cfg.mode),
        proxy_enabled: manager.is_running(),
        backend_status: if manager.is_running() { "running" } else { "stopped" }.into(),
        singbox_bin: cfg.singbox_bin.clone(),
    })
}

#[tauri::command]
pub async fn add_server(state: State<'_, AppState>, server: Server) -> Result<Server, String> {
    let _ = &state;
    let (mut cfg, store) = {
        let cfg = load_cfg()?;
        let store = ConfigStore::new(config_path());
        (cfg, store)
    };
    let saved = add_server(&mut cfg, server).map_err(|e| e.to_string())?;
    store.save(&cfg).map_err(|e| e.to_string())?;
    Ok(saved)
}

#[tauri::command]
pub async fn update_server(state: State<'_, AppState>, server: Server) -> Result<(), String> {
    let _ = &state;
    let mut cfg = load_cfg()?;
    update_server(&mut cfg, server).map_err(|e| e.to_string())?;
    ConfigStore::new(config_path()).save(&cfg).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_server(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = &state;
    let mut cfg = load_cfg()?;
    remove_server(&mut cfg, &id).map_err(|e| e.to_string())?;
    ConfigStore::new(config_path()).save(&cfg).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn select_server(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = &state;
    let mut cfg = load_cfg()?;
    select_server(&mut cfg, &id).map_err(|e| e.to_string())?;
    ConfigStore::new(config_path()).save(&cfg).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_proxy_enabled(
    state: State<'_, AppState>,
    enabled: bool,
    bin: Option<String>,
) -> Result<(), String> {
    let mut manager = state.manager.lock().await;
    if enabled {
        if manager.is_running() {
            return Ok(());
        }
        let cfg = load_cfg()?;
        let bin = bin
            .or_else(|| cfg.singbox_bin.clone())
            .ok_or_else(|| "singbox binary not configured".to_string())?;
        let sb_cfg = build_singbox_config(&cfg).map_err(|e| e.to_string())?;
        manager
            .start(&PathBuf::from(bin), &sb_cfg)
            .await
            .map_err(|e| e.to_string())
    } else {
        manager.stop().await.map_err(|e| e.to_string())
    }
}

#[tauri::command]
pub async fn test_latency(state: State<'_, AppState>, id: String) -> Result<u128, String> {
    let _ = &state;
    let cfg = load_cfg()?;
    let server = cfg
        .servers
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("server not found: {id}"))?;
    pappus_core::server::test_latency(&server.host, server.port, Duration::from_secs(3))
        .await
        .map(|d| d.as_millis())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_logs(state: State<'_, AppState>, limit: Option<usize>) -> Result<Vec<String>, String> {
    let limit = limit.unwrap_or(500);
    let ring = state.logs.ring.read().map_err(|e| e.to_string())?;
    Ok(ring.iter().rev().take(limit).cloned().collect())
}

#[tauri::command]
pub async fn clear_logs(state: State<'_, AppState>) -> Result<(), String> {
    state.logs.clear();
    Ok(())
}
```

> 说明：命令签名中出现 `State` 的可以忽略参数（用 `let _ = &state;`），保持接口一致便于前端调用；`json` 导入在 get_state 未用到时可删除（由 clippy 决定）。

- [x] **Step 3: 修改 main.rs 注册状态与命令**

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use commands::AppState;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::store::ConfigStore;
use pappus_core::config::{config_dir, config_path, lock_path};
use pappus_core::logging::init_logging;

fn main() {
    let store = ConfigStore::new(config_path());
    let cfg = store.load().unwrap_or_default();
    let logs = init_logging(&cfg.logs, &config_dir().join("logs"));
    let mut manager = CoreManager::new();
    let _ = manager.acquire_lock(&lock_path());
    tauri::Builder::default()
        .manage(AppState { manager: tokio::sync::Mutex::new(manager), logs })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::add_server,
            commands::update_server,
            commands::remove_server,
            commands::select_server,
            commands::set_proxy_enabled,
            commands::test_latency,
            commands::get_logs,
            commands::clear_logs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

`src-tauri/Cargo.toml` 追加：

```toml
[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["rt-multi-thread", "sync", "time"] }
pappus-core = { path = "../../../crates/pappus-core" }
```

- [x] **Step 4: 门禁**

Run: `cd apps/pappus-gui/src-tauri && RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin cargo check`、`cargo clippy -- -D warnings`、`cargo fmt --check`；再跑 workspace 门禁
Expected: 全部 PASS

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(gui): tauri commands for state, servers, proxy and logs"
```

---

### Task 4: 前端 api / store / 路由 / 布局

**Files:**
- Create: `apps/pappus-gui/src/api.ts`、`apps/pappus-gui/src/stores/app.ts`、`apps/pappus-gui/src/router.ts`、`apps/pappus-gui/src/components/__tests__/store.spec.ts`
- Modify: `apps/pappus-gui/src/main.ts`（挂 Pinia + router）、`apps/pappus-gui/src/App.vue`（导航布局）

**Interfaces:**
- Consumes: `@tauri-apps/api/core.invoke`、commands（Task 3）
- Produces: `api.ts` 全部类型化函数；`stores/app.ts` 的 `useAppStore`（`load`、`addServer`、`updateServer`、`removeServer`、`selectServer`、`toggleProxy`、`refreshLogs`、`clearLogs`）

- [x] **Step 1: 写失败测试**

`apps/pappus-gui/src/components/__tests__/store.spec.ts`：

```ts
import { beforeEach, describe, expect, it, vi } from "vitest";
import { setActivePinia, createPinia } from "pinia";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";
import { useAppStore } from "../../stores/app";

describe("app store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.mocked(invoke).mockReset();
  });

  it("load() 填充服务器与状态", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({
      servers: [{ id: "1", type: "trojan", name: "demo", host: "h", port: 443, password: "p", cipher: null, sni: null, udp: true }],
      selected_server: "1",
      mode: "manual",
      proxy_enabled: false,
      backend_status: "stopped",
      singbox_bin: null,
    });
    const store = useAppStore();
    await store.load();
    expect(store.servers).toHaveLength(1);
    expect(store.mode).toBe("manual");
    expect(invoke).toHaveBeenCalledWith("get_state");
  });

  it("toggleProxy 调用 set_proxy_enabled", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined);
    const store = useAppStore();
    await store.toggleProxy(true, "/bin/sing-box");
    expect(invoke).toHaveBeenCalledWith("set_proxy_enabled", { enabled: true, bin: "/bin/sing-box" });
  });
});
```

- [x] **Step 2: 运行确认失败**

Run: `cd apps/pappus-gui && npm test`
Expected: FAIL（store/api 不存在）

- [x] **Step 3: 实现**

`apps/pappus-gui/src/api.ts`：

```ts
import { invoke } from "@tauri-apps/api/core";

export interface Server {
  id: string;
  type: "trojan" | "shadowsocks";
  name: string;
  host: string;
  port: number;
  password: string;
  cipher: string | null;
  sni: string | null;
  udp: boolean;
}

export interface AppState {
  servers: Server[];
  selected_server: string | null;
  mode: string;
  proxy_enabled: boolean;
  backend_status: string;
  singbox_bin: string | null;
}

export const api = {
  getState: () => invoke<AppState>("get_state"),
  addServer: (server: Server) => invoke<Server>("add_server", { server }),
  updateServer: (server: Server) => invoke<void>("update_server", { server }),
  removeServer: (id: string) => invoke<void>("remove_server", { id }),
  selectServer: (id: string) => invoke<void>("select_server", { id }),
  setProxyEnabled: (enabled: boolean, bin: string | null) =>
    invoke<void>("set_proxy_enabled", { enabled, bin }),
  testLatency: (id: string) => invoke<number>("test_latency", { id }),
  getLogs: (limit: number) => invoke<string[]>("get_logs", { limit }),
  clearLogs: () => invoke<void>("clear_logs"),
};
```

`apps/pappus-gui/src/stores/app.ts`：

```ts
import { defineStore } from "pinia";
import { api, type AppState, type Server } from "../api";

interface AppStoreState extends AppState {
  logs: string[];
  loading: boolean;
}

export const useAppStore = defineStore("app", {
  state: (): AppStoreState => ({
    servers: [],
    selected_server: null,
    mode: "manual",
    proxy_enabled: false,
    backend_status: "stopped",
    singbox_bin: null,
    logs: [],
    loading: false,
  }),
  actions: {
    async load() {
      this.loading = true;
      try {
        const state = await api.getState();
        Object.assign(this, state);
      } finally {
        this.loading = false;
      }
    },
    async addServer(server: Server) {
      const saved = await api.addServer(server);
      this.servers.push(saved);
      if (!this.selected_server) this.selected_server = saved.id;
    },
    async updateServer(server: Server) {
      await api.updateServer(server);
      const idx = this.servers.findIndex((s) => s.id === server.id);
      if (idx >= 0) this.servers[idx] = server;
    },
    async removeServer(id: string) {
      await api.removeServer(id);
      this.servers = this.servers.filter((s) => s.id !== id);
      if (this.selected_server === id) this.selected_server = null;
    },
    async selectServer(id: string) {
      await api.selectServer(id);
      this.selected_server = id;
    },
    async toggleProxy(enabled: boolean) {
      await api.setProxyEnabled(enabled, this.singbox_bin);
      this.proxy_enabled = enabled;
      this.backend_status = enabled ? "running" : "stopped";
    },
    async refreshLogs() {
      this.logs = await api.getLogs(500);
    },
    async clearLogs() {
      await api.clearLogs();
      this.logs = [];
    },
  },
});
```

`apps/pappus-gui/src/router.ts`：

```ts
import { createRouter, createWebHashHistory } from "vue-router";
import ServersView from "./views/ServersView.vue";
import LogsView from "./views/LogsView.vue";

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/servers" },
    { path: "/servers", component: ServersView },
    { path: "/logs", component: LogsView },
  ],
});
```

> 说明：`ServersView.vue` / `LogsView.vue` 在 Task 5/6 创建；本任务先创建两个占位组件（仅模板文本），避免路由解析失败。

`apps/pappus-gui/src/views/ServersView.vue`（占位）：

```vue
<template><div>Servers</div></template>
```

`apps/pappus-gui/src/views/LogsView.vue`（占位）：

```vue
<template><div>Logs</div></template>
```

`apps/pappus-gui/src/main.ts`：

```ts
import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import { router } from "./router";

createApp(App).use(createPinia()).use(router).mount("#app");
```

`apps/pappus-gui/src/App.vue`：

```vue
<script setup lang="ts">
import { RouterLink, RouterView } from "vue-router";
</script>

<template>
  <div class="layout">
    <nav class="nav">
      <RouterLink to="/servers">Servers</RouterLink>
      <RouterLink to="/logs">Logs</RouterLink>
    </nav>
    <main class="content">
      <RouterView />
    </main>
  </div>
</template>

<style scoped>
.layout { display: flex; height: 100vh; font-family: system-ui, sans-serif; }
.nav { width: 160px; border-right: 1px solid #ddd; padding: 16px; display: flex; flex-direction: column; gap: 8px; }
.content { flex: 1; padding: 16px; overflow: auto; }
</style>
```

- [x] **Step 4: 门禁**

Run: `cd apps/pappus-gui && npm test`、`npm run build`；再跑 workspace 门禁
Expected: 全部 PASS

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(gui): typed api, pinia store, router and app layout"
```

---

### Task 5: 服务器管理界面

**Files:**
- Create: `apps/pappus-gui/src/views/ServersView.vue`（完整实现）、`apps/pappus-gui/src/components/ServerItem.vue`、`apps/pappus-gui/src/components/AddServerModal.vue`、`apps/pappus-gui/src/components/__tests__/ServerItem.spec.ts`、`apps/pappus-gui/src/components/__tests__/AddServerModal.spec.ts`

**Interfaces:**
- Consumes: `useAppStore`、`api.Server`
- Produces: 服务器页（列表、添加弹窗、编辑/删除/选中/延迟测试按钮）

- [x] **Step 1: 写失败测试**

`apps/pappus-gui/src/components/__tests__/ServerItem.spec.ts`：

```ts
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import ServerItem from "../ServerItem.vue";
import type { Server } from "../../api";

const server: Server = {
  id: "1", type: "trojan", name: "demo", host: "example.com",
  port: 443, password: "pw", cipher: null, sni: "cdn.example.com", udp: true,
};

describe("ServerItem", () => {
  it("渲染服务器信息并支持选中", async () => {
    const wrapper = mount(ServerItem, { props: { server, selected: false } });
    expect(wrapper.text()).toContain("demo");
    expect(wrapper.text()).toContain("example.com");
    await wrapper.find(".select").trigger("click");
    expect(wrapper.emitted("select")![0]).toEqual(["1"]);
  });
});
```

`apps/pappus-gui/src/components/__tests__/AddServerModal.spec.ts`：

```ts
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import AddServerModal from "../AddServerModal.vue";

describe("AddServerModal", () => {
  it("缺少必填项时不提交", async () => {
    const wrapper = mount(AddServerModal, { props: { open: true } });
    await wrapper.find("form").trigger("submit.prevent");
    expect(wrapper.emitted("save")).toBeUndefined();
  });

  it("填写必填项后提交 Server", async () => {
    const wrapper = mount(AddServerModal, { props: { open: true } });
    await wrapper.find("#name").setValue("demo");
    await wrapper.find("#host").setValue("example.com");
    await wrapper.find("#port").setValue("443");
    await wrapper.find("#password").setValue("pw");
    await wrapper.find("form").trigger("submit.prevent");
    const saved = wrapper.emitted("save")![0][0] as any;
    expect(saved.name).toBe("demo");
    expect(saved.type).toBe("trojan");
  });
});
```

- [x] **Step 2: 运行确认失败**

Run: `cd apps/pappus-gui && npm test`
Expected: FAIL（组件不存在）

- [x] **Step 3: 实现**

`apps/pappus-gui/src/components/ServerItem.vue`：

```vue
<script setup lang="ts">
import type { Server } from "../api";

defineProps<{ server: Server; selected: boolean }>();
const emit = defineEmits<{
  select: [id: string];
  edit: [server: Server];
  remove: [id: string];
  test: [id: string];
}>();
</script>

<template>
  <li class="server" :class="{ selected }">
    <button class="select" data-test="select" @click="emit('select', server.id)">
      {{ server.name }}
    </button>
    <span class="meta">{{ server.type }} · {{ server.host }}:{{ server.port }}</span>
    <span class="actions">
      <button @click="emit('test', server.id)">Ping</button>
      <button @click="emit('edit', server)">Edit</button>
      <button @click="emit('remove', server.id)">Delete</button>
    </span>
  </li>
</template>

<style scoped>
.server { display: flex; gap: 12px; align-items: center; padding: 8px; border-bottom: 1px solid #eee; }
.server.selected { background: #eef6ff; }
.meta { color: #666; font-size: 12px; }
.actions { margin-left: auto; display: flex; gap: 6px; }
</style>
```

`apps/pappus-gui/src/components/AddServerModal.vue`：

```vue
<script setup lang="ts">
import { reactive, watch } from "vue";
import type { Server } from "../api";

const props = defineProps<{ open: boolean; editing: Server | null }>();
const emit = defineEmits<{ save: [server: Server]; close: [] }>();

const form = reactive({
  type_: "trojan" as "trojan" | "shadowsocks",
  name: "",
  host: "",
  port: 443,
  password: "",
  cipher: "aes-256-gcm",
  sni: "",
  udp: true,
});

watch(
  () => [props.open, props.editing] as const,
  () => {
    if (!props.open) return;
    const e = props.editing;
    form.type_ = e?.type ?? "trojan";
    form.name = e?.name ?? "";
    form.host = e?.host ?? "";
    form.port = e?.port ?? 443;
    form.password = e?.password ?? "";
    form.cipher = e?.cipher ?? "aes-256-gcm";
    form.sni = e?.sni ?? "";
    form.udp = e?.udp ?? true;
  }
);

const required = ["name", "host", "password"] as const;
const errors = reactive<Record<string, string>>({});

function validate(): boolean {
  Object.keys(errors).forEach((k) => delete errors[k]);
  for (const key of required) {
    if (!form[key].trim()) errors[key] = "required";
  }
  if (form.port < 1 || form.port > 65535) errors.port = "invalid";
  if (form.type_ === "shadowsocks" && !form.cipher.trim()) errors.cipher = "required";
  return Object.keys(errors).length === 0;
}

function submit() {
  if (!validate()) return;
  emit("save", {
    id: props.editing?.id ?? "",
    type: form.type_,
    name: form.name.trim(),
    host: form.host.trim(),
    port: form.port,
    password: form.password,
    cipher: form.type_ === "shadowsocks" ? form.cipher : null,
    sni: form.type_ === "trojan" ? form.sni || null : null,
    udp: form.udp,
  });
}
</script>

<template>
  <div v-if="open" class="overlay">
    <form class="modal" @submit.prevent="submit">
      <h2>{{ editing ? "Edit Server" : "Add Server" }}</h2>
      <label>Type
        <select v-model="form.type_">
          <option value="trojan">Trojan</option>
          <option value="shadowsocks">Shadowsocks</option>
        </select>
      </label>
      <label>Name <input id="name" v-model="form.name" /><span v-if="errors.name">{{ errors.name }}</span></label>
      <label>Host <input id="host" v-model="form.host" /><span v-if="errors.host">{{ errors.host }}</span></label>
      <label>Port <input id="port" v-model.number="form.port" type="number" /><span v-if="errors.port">{{ errors.port }}</span></label>
      <label>Password <input id="password" v-model="form.password" type="password" /><span v-if="errors.password">{{ errors.password }}</span></label>
      <label v-if="form.type_ === 'shadowsocks'">Cipher <input id="cipher" v-model="form.cipher" /></label>
      <label v-if="form.type_ === 'trojan'">SNI <input id="sni" v-model="form.sni" /></label>
      <label><input v-model="form.udp" type="checkbox" /> UDP</label>
      <div class="actions">
        <button type="button" @click="emit('close')">Cancel</button>
        <button type="submit">{{ editing ? "Save" : "Add" }}</button>
      </div>
    </form>
  </div>
</template>

<style scoped>
.overlay { position: fixed; inset: 0; background: rgba(0,0,0,.35); display: grid; place-items: center; }
.modal { background: #fff; padding: 20px; border-radius: 8px; width: 360px; display: flex; flex-direction: column; gap: 10px; }
.actions { display: flex; justify-content: flex-end; gap: 8px; }
span { color: #c00; font-size: 12px; }
</style>
```

`apps/pappus-gui/src/views/ServersView.vue`：

```vue
<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useAppStore } from "../stores/app";
import type { Server } from "../api";
import ServerItem from "../components/ServerItem.vue";
import AddServerModal from "../components/AddServerModal.vue";

const store = useAppStore();
const showModal = ref(false);
const editing = ref<Server | null>(null);
const latency = ref<Record<string, number | "…" | "timeout">>({});

onMounted(() => store.load());

async function onSave(server: Server) {
  if (server.id) {
    await store.updateServer(server);
  } else {
    await store.addServer(server);
  }
  showModal.value = false;
  editing.value = null;
}

function openAdd() {
  editing.value = null;
  showModal.value = true;
}

function openEdit(server: Server) {
  editing.value = server;
  showModal.value = true;
}

async function onTest(id: string) {
  latency.value[id] = "…";
  try {
    latency.value[id] = await store.testLatency?.(id) ?? 0;
  } catch {
    latency.value[id] = "timeout";
  }
}
</script>

<template>
  <div>
    <div class="head">
      <h2>Servers</h2>
      <button @click="openAdd">Add Server</button>
    </div>
    <ul>
      <ServerItem
        v-for="s in store.servers"
        :key="s.id"
        :server="s"
        :selected="s.id === store.selected_server"
        @select="store.selectServer"
        @edit="openEdit"
        @remove="store.removeServer"
        @test="onTest"
      />
    </ul>
    <AddServerModal :open="showModal" :editing="editing" @save="onSave" @close="showModal = false" />
  </div>
</template>

<style scoped>
.head { display: flex; justify-content: space-between; align-items: center; }
ul { list-style: none; padding: 0; }
</style>
```

> 说明：`store.testLatency` 需要在本任务中同步加入 store actions：

```ts
async testLatency(id: string) {
  return api.testLatency(id);
},
```

- [x] **Step 4: 门禁**

Run: `cd apps/pappus-gui && npm test`、`npm run build`；再跑 workspace 门禁
Expected: 全部 PASS

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(gui): server management UI with add/edit/delete/select/ping"
```

---

### Task 6: 日志页、状态栏与收尾

**Files:**
- Create: `apps/pappus-gui/src/views/LogsView.vue`（完整实现）、`apps/pappus-gui/src/components/__tests__/LogsView.spec.ts`
- Modify: `apps/pappus-gui/src/App.vue`（顶部状态栏：代理开关、模式、后端状态）

**Interfaces:**
- Consumes: `useAppStore`（`logs`、`refreshLogs`、`clearLogs`、`toggleProxy`、`proxy_enabled`、`mode`、`backend_status`）
- Produces: 日志页 + 状态栏；M2 收尾门禁与 README 更新

- [x] **Step 1: 写失败测试**

`apps/pappus-gui/src/components/__tests__/LogsView.spec.ts`：

```ts
import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import LogsView from "../../views/LogsView.vue";
import { createPinia, setActivePinia } from "pinia";
import { useAppStore } from "../../stores/app";

describe("LogsView", () => {
  it("渲染日志并支持过滤", async () => {
    setActivePinia(createPinia());
    const store = useAppStore();
    store.logs = ["INFO ok", "ERROR boom", "INFO fine"];
    const wrapper = mount(LogsView);
    expect(wrapper.text()).toContain("boom");
    await wrapper.find("input").setValue("ERROR");
    expect(wrapper.text()).toContain("boom");
    expect(wrapper.text()).not.toContain("fine");
  });
});
```

- [x] **Step 2: 运行确认失败**

Run: `cd apps/pappus-gui && npm test`
Expected: FAIL（LogsView 占位或逻辑缺失）

- [x] **Step 3: 实现**

`apps/pappus-gui/src/views/LogsView.vue`：

```vue
<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useAppStore } from "../stores/app";

const store = useAppStore();
const filter = ref("");
let timer: ReturnType<typeof setInterval> | undefined;

const visible = computed(() =>
  store.logs.filter((l) => !filter.value || l.includes(filter.value))
);

onMounted(() => {
  store.refreshLogs();
  timer = setInterval(() => store.refreshLogs(), 2000);
});

onUnmounted(() => {
  if (timer) clearInterval(timer);
});

async function copyAll() {
  await navigator.clipboard.writeText(store.logs.join("\n"));
}
</script>

<template>
  <div>
    <div class="head">
      <h2>Logs</h2>
      <input v-model="filter" placeholder="filter..." />
      <button @click="store.clearLogs">Clear</button>
      <button @click="copyAll">Copy</button>
    </div>
    <pre class="logs">{{ visible.join("\n") }}</pre>
  </div>
</template>

<style scoped>
.head { display: flex; gap: 8px; align-items: center; }
.logs { background: #111; color: #9f9; padding: 12px; min-height: 300px; overflow: auto; white-space: pre-wrap; }
</style>
```

`apps/pappus-gui/src/App.vue`（加入状态栏）：

```vue
<script setup lang="ts">
import { onMounted } from "vue";
import { RouterLink, RouterView } from "vue-router";
import { useAppStore } from "./stores/app";

const store = useAppStore();
onMounted(() => store.load());
</script>

<template>
  <div class="layout">
    <aside class="side">
      <div class="brand">Pappus</div>
      <nav class="nav">
        <RouterLink to="/servers">Servers</RouterLink>
        <RouterLink to="/logs">Logs</RouterLink>
      </nav>
      <div class="status">
        <label>
          <input
            type="checkbox"
            :checked="store.proxy_enabled"
            @change="store.toggleProxy(($event.target as HTMLInputElement).checked)"
          />
          Proxy {{ store.proxy_enabled ? "ON" : "OFF" }}
        </label>
        <div>Mode: {{ store.mode }}</div>
        <div>Backend: {{ store.backend_status }}</div>
      </div>
    </aside>
    <main class="content">
      <RouterView />
    </main>
  </div>
</template>

<style scoped>
.layout { display: flex; height: 100vh; font-family: system-ui, sans-serif; }
.side { width: 180px; border-right: 1px solid #ddd; padding: 16px; display: flex; flex-direction: column; gap: 12px; }
.nav { display: flex; flex-direction: column; gap: 8px; }
.status { margin-top: auto; font-size: 12px; color: #555; display: flex; flex-direction: column; gap: 4px; }
.content { flex: 1; padding: 16px; overflow: auto; }
</style>
```

更新 `README.md`，追加：

```markdown
## GUI（M2）

```bash
cd apps/pappus-gui
npm install
npm run tauri dev
```

首次运行需先配置 sing-box 路径：CLI 执行
`pappus servers add ...` 与配置文件中的 `singbox_bin` 字段。
```

- [x] **Step 4: 门禁与真机构建**

Run: `cd apps/pappus-gui && npm test && npm run build`；workspace 门禁；最后：

```bash
cd apps/pappus-gui
export npm_config_cache=$(mktemp -d /tmp/npm-cache.XXXXXX)
export RUSTUP_TOOLCHAIN=1.87.0-aarch64-apple-darwin
npx tauri build --debug --no-bundle
```

Expected: 全部 PASS；`src-tauri/target/debug/pappus-gui` 可执行文件生成

- [x] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(gui): logs view, proxy toggle status bar and M2 polish"
```

---

## M2 完成标准（对照需求文档/PRD）

- [x] `apps/pappus-gui` 可 `npm run dev` 启动；`npx tauri build --debug --no-bundle` 在 macOS arm64 通过
- [x] 服务器页：列表、添加（手动表单）、编辑、删除、选中、延迟测试
- [x] 状态栏：代理开关（调用 core 启停 sing-box）、模式与后端状态显示
- [x] 日志页：实时刷新、过滤、清空、复制
- [x] 前端组件测试 + `vue-tsc` 类型检查全绿；core/CLI 既有测试不受影响
- [x] GUI 不直接读写配置文件，全部经由 core

## 执行记录（2026-08-11）

- Task 1 `ae91742`、Task 2 `c7818ca`、Task 3 `19e0cda`、Task 4 `19083d0`、Task 5 `1b2d913`、Task 6 `6659355`，计划文档收尾 `5e3fe36`
- 门禁全绿：前端 vitest 6 用例 + `vue-tsc`/vite 构建；workspace `cargo test`（core 28 + cli 3 + smoke 1）/ clippy / fmt；src-tauri 独立 clippy/fmt；`npx tauri build --debug --no-bundle` 产出 macOS arm64 可执行文件（约 28MB）
- 已接受的实现偏差：
  1. **MSRV 锁定**：tauri 传递依赖（darling、serde_with、time、plist）最新版要求 rustc 1.88，本机为 1.87；已将 `src-tauri/Cargo.lock` 锁定到兼容 1.87 的版本
  2. **serde 字段契约**：Rust 端 `Server` 经 `#[serde(rename = "type")]` 序列化为 `type`，前端 API/组件统一使用 `type`（表单内部状态仍用 `type_`），确保 Tauri invoke 反序列化一致
  3. **历史清理**：早期提交误入 `src-tauri/target/`（约 900MB），已重写本地未推送历史移除，`.gitignore` 覆盖 `target/` 与 `gen/`，`.git` 体积恢复正常
- 遗留事项：`bundle.active=false`（图标与打包配置在 M4 处理）
