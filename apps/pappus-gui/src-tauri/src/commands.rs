use pappus_core::backend::config::build_singbox_config;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::config_path;
use pappus_core::config::model::{AppConfig, ProxyMode, Server};
use pappus_core::config::store::ConfigStore;
use pappus_core::logging::LogHandle;
use pappus_core::server::{
    add_server as core_add_server, remove_server as core_remove_server,
    select_server as core_select_server, update_server as core_update_server,
};
use serde::Serialize;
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
        backend_status: if manager.is_running() {
            "running"
        } else {
            "stopped"
        }
        .into(),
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
    let saved = core_add_server(&mut cfg, server).map_err(|e| e.to_string())?;
    store.save(&cfg).map_err(|e| e.to_string())?;
    Ok(saved)
}

#[tauri::command]
pub async fn update_server(state: State<'_, AppState>, server: Server) -> Result<(), String> {
    let _ = &state;
    let mut cfg = load_cfg()?;
    core_update_server(&mut cfg, server).map_err(|e| e.to_string())?;
    ConfigStore::new(config_path())
        .save(&cfg)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_server(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = &state;
    let mut cfg = load_cfg()?;
    core_remove_server(&mut cfg, &id).map_err(|e| e.to_string())?;
    ConfigStore::new(config_path())
        .save(&cfg)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn select_server(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = &state;
    let mut cfg = load_cfg()?;
    core_select_server(&mut cfg, &id).map_err(|e| e.to_string())?;
    ConfigStore::new(config_path())
        .save(&cfg)
        .map_err(|e| e.to_string())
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
pub async fn get_logs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<String>, String> {
    let limit = limit.unwrap_or(500);
    let ring = state.logs.ring.read().map_err(|e| e.to_string())?;
    Ok(ring.iter().rev().take(limit).cloned().collect())
}

#[tauri::command]
pub async fn clear_logs(state: State<'_, AppState>) -> Result<(), String> {
    state.logs.clear();
    Ok(())
}

#[tauri::command]
pub async fn set_locale(state: State<'_, AppState>, locale: String) -> Result<(), String> {
    let _ = &state;
    let mut cfg = load_cfg()?;
    cfg.i18n = locale;
    ConfigStore::new(config_path())
        .save(&cfg)
        .map_err(|e| e.to_string())
}
