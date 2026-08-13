use pappus_core::backend::binary::{kernel_info, resolve_singbox_bin};
use pappus_core::backend::config::build_singbox_config;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::model::{AppConfig, ProxyMode};
use pappus_core::config::store::ConfigStore;
use pappus_core::config::{config_dir, config_path, lock_path};
use pappus_core::diagnose::{build_report, fill_server_latency};
use pappus_core::runtime::endpoints_from_cfg;
use pappus_core::server::{select_server, test_latency};
use pappus_core::system_proxy::{default_proxy, NoopProxy, SystemProxy};
use pappus_core::traffic::fetch_traffic;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

const PROTOCOL_VERSION: &str = "2024-11-05";

fn bundled_bin() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [
        dir.join("resources/sing-box/sing-box"),
        dir.join("../Resources/sing-box"),
        dir.join("sing-box"),
    ]
    .into_iter()
    .find(|p| p.exists())
}

fn load_cfg() -> Result<AppConfig, String> {
    ConfigStore::new(config_path())
        .load()
        .map_err(|e| e.to_string())
}

fn tool(name: &str, description: &str, input: Value) -> Value {
    json!({ "name": name, "description": description, "inputSchema": input })
}

fn empty_input() -> Value {
    json!({ "type": "object", "properties": {} })
}

fn tool_defs(allow_write: bool) -> Vec<Value> {
    let mut tools = vec![
        tool(
            "get_status",
            "当前模式、代理开关、内核运行状态、系统代理一致性",
            empty_input(),
        ),
        tool("get_traffic", "累计上传/下载字节", empty_input()),
        tool("list_servers", "列出服务器（不含密码）", empty_input()),
        tool(
            "test_latency",
            "测试指定服务器 TCP 延迟",
            json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] }),
        ),
        tool(
            "get_logs",
            "读取最近日志（可按级别过滤）",
            json!({ "type": "object", "properties": { "limit": { "type": "number" }, "level": { "type": "string" } } }),
        ),
        tool("get_kernel_info", "内核版本/架构/来源", empty_input()),
        tool("diagnose", "结构化诊断报告（diagnose.v1）", empty_input()),
    ];
    if allow_write {
        tools.extend([
            tool(
                "set_proxy",
                "开启/关闭代理（仅无头环境；GUI 运行时不可用）",
                json!({ "type": "object", "properties": { "enabled": { "type": "boolean" } }, "required": ["enabled"] }),
            ),
            tool(
                "set_mode",
                "切换模式：local/manual/pac/global",
                json!({ "type": "object", "properties": { "mode": { "type": "string" } }, "required": ["mode"] }),
            ),
            tool(
                "select_server",
                "选择当前服务器",
                json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] }),
            ),
        ]);
    }
    tools
}

fn param<'a>(params: &'a Value, key: &str) -> Option<&'a Value> {
    params.get(key)
}

async fn call_tool(name: &str, params: &Value, allow_write: bool) -> Result<Value, String> {
    let mut cfg = load_cfg()?;
    match name {
        "get_status" => {
            let mut m = CoreManager::new();
            let running = m.acquire_lock(&lock_path()).is_err();
            let proxy: Box<dyn SystemProxy> =
                default_proxy().unwrap_or_else(|_| Box::new(NoopProxy));
            let consistent = endpoints_from_cfg(&cfg)
                .ok()
                .and_then(|e| proxy.matches(&cfg.mode, &e).ok());
            Ok(json!({
                "mode": serde_json::to_value(cfg.mode).ok().and_then(|v| v.as_str().map(|s| s.to_string())).unwrap_or_default(),
                "kernelRunning": running,
                "systemProxyConsistent": consistent,
                "selectedServer": cfg.selected_server,
            }))
        }
        "get_traffic" => {
            let t = fetch_traffic(pappus_core::traffic::clash_api_port(
                cfg.proxy.mixed_port,
                cfg.proxy.pac_port,
            ))
            .await
            .unwrap_or_default();
            Ok(json!({ "up": t.up, "down": t.down }))
        }
        "list_servers" => Ok(json!({
            "servers": cfg.servers.iter().map(|s| json!({
                "id": s.id, "type": s.type_, "name": s.name, "host": s.host, "port": s.port
            })).collect::<Vec<_>>()
        })),
        "test_latency" => {
            let id = param(params, "id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let server = cfg
                .servers
                .iter()
                .find(|s| s.id == id)
                .ok_or_else(|| format!("server not found: {id}"))?;
            match test_latency(&server.host, server.port, Duration::from_secs(3)).await {
                Ok(d) => Ok(json!({ "latencyMs": d.as_millis() })),
                Err(e) => Err(format!("latency failed: {e}")),
            }
        }
        "get_logs" => {
            let limit = param(params, "limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(100)
                .min(500) as usize;
            let level = param(params, "level")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let path = config_dir().join("logs/pappus.log");
            let raw = std::fs::read_to_string(&path).unwrap_or_default();
            let mut lines: Vec<String> = raw
                .lines()
                .filter(|l| level.is_empty() || l.contains(&level))
                .map(pappus_core::backend::manager::sanitize_log_line)
                .collect();
            if lines.len() > limit {
                lines = lines[lines.len() - limit..].to_vec();
            }
            Ok(json!({ "logs": lines }))
        }
        "get_kernel_info" => {
            let bin =
                resolve_singbox_bin(cfg.singbox_bin.clone().map(PathBuf::from), bundled_bin())
                    .map_err(|e| e.to_string())?;
            let info = kernel_info(&bin, "bundled").map_err(|e| e.to_string())?;
            Ok(json!({ "version": info.version, "arch": info.arch, "source": info.source }))
        }
        "diagnose" => {
            let proxy: Box<dyn SystemProxy> =
                default_proxy().unwrap_or_else(|_| Box::new(NoopProxy));
            let bin =
                resolve_singbox_bin(cfg.singbox_bin.clone().map(PathBuf::from), bundled_bin()).ok();
            let mut report = build_report(
                &cfg,
                None,
                bin.as_deref(),
                &*proxy,
                &config_dir().join("logs/pappus.log"),
            )
            .await;
            fill_server_latency(&mut report, Duration::from_secs(3)).await;
            Ok(serde_json::to_value(&report).unwrap_or(Value::Null))
        }
        "set_proxy" if allow_write => {
            let enabled = param(params, "enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let mut m = CoreManager::new();
            m.acquire_lock(&lock_path())
                .map_err(|_| "another instance is running".to_string())?;
            if enabled {
                let sb = build_singbox_config(&cfg).map_err(|e| e.to_string())?;
                let bin =
                    resolve_singbox_bin(cfg.singbox_bin.clone().map(PathBuf::from), bundled_bin())
                        .map_err(|e| e.to_string())?;
                m.start(&bin, &sb).await.map_err(|e| e.to_string())?;
                if let Ok(proxy) = default_proxy() {
                    if let Ok(endpoints) = endpoints_from_cfg(&cfg) {
                        let _ = proxy.apply(&cfg.mode, &endpoints);
                    }
                }
                Ok(json!({ "proxy": "on" }))
            } else {
                m.stop().await.map_err(|e| e.to_string())?;
                if let Ok(proxy) = default_proxy() {
                    let _ = proxy.clear();
                }
                Ok(json!({ "proxy": "off" }))
            }
        }
        "set_mode" if allow_write => {
            let mode = param(params, "mode")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            cfg.mode = match mode.as_str() {
                "global" => ProxyMode::Global,
                "pac" => ProxyMode::Pac,
                "manual" => ProxyMode::Manual,
                _ => ProxyMode::Local,
            };
            ConfigStore::new(config_path())
                .save(&cfg)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "mode": mode }))
        }
        "select_server" if allow_write => {
            let id = param(params, "id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            select_server(&mut cfg, &id).map_err(|e| e.to_string())?;
            ConfigStore::new(config_path())
                .save(&cfg)
                .map_err(|e| e.to_string())?;
            Ok(json!({ "selected": id }))
        }
        _ => Err(format!("tool not found or write disabled: {name}")),
    }
}

async fn handle_request(req: Value, allow_write: bool) -> Value {
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req
        .get("method")
        .and_then(|m| m.as_str())
        .unwrap_or("")
        .to_string();
    match method.as_str() {
        "initialize" => json!({
            "jsonrpc": "2.0", "id": id,
            "result": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "pappus", "version": "0.1.0" }
            }
        }),
        "tools/list" => json!({
            "jsonrpc": "2.0", "id": id,
            "result": { "tools": tool_defs(allow_write) }
        }),
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or(Value::Null);
            let name = params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let args = params.get("arguments").cloned().unwrap_or(Value::Null);
            match call_tool(&name, &args, allow_write).await {
                Ok(value) => json!({
                    "jsonrpc": "2.0", "id": id,
                    "result": { "content": [{ "type": "text", "text": serde_json::to_string(&value).unwrap_or_default() }] }
                }),
                Err(msg) => json!({
                    "jsonrpc": "2.0", "id": id,
                    "error": { "code": -32000, "message": msg }
                }),
            }
        }
        _ if method.starts_with("notifications/") => Value::Null,
        _ => json!({
            "jsonrpc": "2.0", "id": id,
            "error": { "code": -32601, "message": "method not found" }
        }),
    }
}

#[tokio::main]
async fn main() {
    let allow_write = std::env::args().any(|a| a == "--allow-write");
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(32);
    tokio::task::spawn_blocking(move || {
        use std::io::BufRead;
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            let line = line.trim().to_string();
            if line.is_empty() {
                continue;
            }
            if tx.blocking_send(line).is_err() {
                break;
            }
        }
    });
    while let Some(line) = rx.recv().await {
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let resp = handle_request(req, allow_write).await;
        if resp != Value::Null {
            println!("{}", resp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_config_dir() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("PAPPUS_CONFIG_DIR", dir.path());
        dir
    }

    #[tokio::test]
    async fn initialize_and_tools_list() {
        with_config_dir();
        let req = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}});
        let resp = handle_request(req, false).await;
        assert_eq!(resp["result"]["protocolVersion"], PROTOCOL_VERSION);
        let req = json!({"jsonrpc":"2.0","id":2,"method":"tools/list"});
        let resp = handle_request(req, false).await;
        let names: Vec<&str> = resp["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert!(names.contains(&"get_status"));
        assert!(!names.contains(&"set_proxy"));
        let req = json!({"jsonrpc":"2.0","id":3,"method":"tools/list"});
        let resp = handle_request(req, true).await;
        let names: Vec<&str> = resp["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        assert!(names.contains(&"set_proxy"));
    }

    #[tokio::test]
    async fn get_status_tool() {
        let _dir = with_config_dir();
        let req = json!({
            "jsonrpc":"2.0","id":1,"method":"tools/call",
            "params":{"name":"get_status","arguments":{}}
        });
        let resp = handle_request(req, false).await;
        assert!(resp.get("error").is_none(), "unexpected error: {resp}");
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("kernelRunning"));
    }
}
