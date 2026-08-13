use base64::Engine as _;
use pappus_core::backend::binary::{kernel_info, resolve_singbox_bin, KernelInfo};
use pappus_core::backend::config::build_singbox_config;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::config_path;
use pappus_core::config::model::{AppConfig, ProxyMode, Server, Subscription, Theme};
use pappus_core::config::store::ConfigStore;
use pappus_core::logging::LogHandle;
use pappus_core::pac::PacServer;
use pappus_core::qrcode::{decode_qrcode_png, generate_qrcode_png};
use pappus_core::runtime::{build_pac_with_gfwlist, endpoints_from_cfg};
use pappus_core::server::{
    add_server as core_add_server, remove_server as core_remove_server,
    select_server as core_select_server, update_server as core_update_server,
};
use pappus_core::share_link::parse_share_link as core_parse_share_link;
use pappus_core::subscription::{fetch_subscription, merge_nodes};
use pappus_core::system_proxy::{default_proxy, SystemProxy};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager, State};
use tokio::sync::watch;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::tray;

/// 系统代理自动对账：代理开启且处于 PAC/全局模式时，定期检查系统代理是否仍匹配，
/// 被系统/其他软件清掉后自动重新应用，避免"用着用着失效"。
pub async fn reconcile_system_proxy(state: &AppState) {
    let cfg = match load_cfg() {
        Ok(c) => c,
        Err(_) => return,
    };
    if cfg.mode == ProxyMode::Local || cfg.mode == ProxyMode::Manual {
        return;
    }
    let manager = state.manager.lock().await;
    if !manager.is_running() {
        return;
    }
    drop(manager);
    let Ok(proxy) = default_proxy() else {
        return;
    };
    let Ok(endpoints) = endpoints_from_cfg(&cfg) else {
        return;
    };
    match proxy.matches(&cfg.mode, &endpoints) {
        Ok(true) => {}
        Ok(false) => {
            tracing::warn!("system proxy drifted, re-applying");
            if let Err(e) = proxy.apply(&cfg.mode, &endpoints) {
                tracing::warn!("system proxy re-apply failed: {e}");
            }
        }
        Err(e) => {
            tracing::warn!("system proxy check failed: {e}");
        }
    }
}

/// 订阅自动刷新：对到期的订阅拉取并合并节点（静默，失败保留旧节点）。
pub async fn refresh_due_subscriptions() {
    let mut cfg = match load_cfg() {
        Ok(c) => c,
        Err(_) => return,
    };
    let hours = cfg.subscriptions_auto_refresh_hours;
    if hours == 0 {
        return;
    }
    let mut changed = false;
    for i in 0..cfg.subscriptions.len() {
        if pappus_core::subscription::is_due(&cfg.subscriptions[i], hours) {
            let url = cfg.subscriptions[i].url.clone();
            match fetch_subscription(&url, Duration::from_secs(15)).await {
                Ok(nodes) => {
                    let name = cfg.subscriptions[i].name.clone();
                    merge_nodes(&mut cfg.subscriptions[i], nodes.clone());
                    changed = true;
                    tracing::info!(
                        sub = %name,
                        count = nodes.len(),
                        "auto refreshed subscription"
                    );
                }
                Err(e) => {
                    tracing::warn!(
                        sub = %cfg.subscriptions[i].name,
                        error = %e,
                        "auto refresh failed"
                    );
                }
            }
        }
    }
    if changed {
        let _ = ConfigStore::new(config_path()).save(&cfg);
    }
}

pub struct AppState {
    pub manager: Mutex<CoreManager>,
    pub logs: LogHandle,
    pub pac: Mutex<Option<(PacServer, watch::Sender<bool>)>>,
    pub warning: Mutex<Option<String>>,
    pub enabled: Mutex<bool>,
}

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
    pub theme: String,
    pub subscriptions_auto_refresh_hours: u32,
}

#[derive(Serialize)]
pub struct StateView {
    pub servers: Vec<Server>,
    pub subscriptions: Vec<Subscription>,
    pub selected_server: Option<String>,
    pub mode: String,
    pub proxy_enabled: bool,
    pub backend_status: String,
    pub singbox_bin: Option<String>,
    pub kernel: Option<KernelInfo>,
    pub warning: Option<String>,
}

pub(crate) fn load_cfg() -> Result<AppConfig, String> {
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

fn gfwlist_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .resolve("resources/gfwlist.txt", BaseDirectory::Resource)
        .ok()
}

pub(crate) fn bundled_bin(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .resolve("resources/sing-box/sing-box", BaseDirectory::Resource)
        .ok()
        .filter(|p| p.exists())
}

fn load_gfw_rules(path: &Option<PathBuf>) -> pappus_core::pac::GfwRules {
    path.as_ref()
        .and_then(|p| pappus_core::pac::load_gfwlist(p).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub async fn get_state(state: State<'_, AppState>, app: AppHandle) -> Result<StateView, String> {
    let cfg = load_cfg()?;
    let manager = state.manager.lock().await;
    let kernel = resolve_singbox_bin(
        cfg.singbox_bin.clone().map(PathBuf::from),
        bundled_bin(&app),
    )
    .and_then(|bin| kernel_info(&bin, "bundled"))
    .ok();
    Ok(StateView {
        servers: cfg.servers.clone(),
        subscriptions: cfg.subscriptions.clone(),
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
        kernel,
        warning: state.warning.lock().await.clone(),
    })
}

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
    ConfigStore::new(config_path())
        .save(&cfg)
        .map_err(|e| e.to_string())?;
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
    let nodes = fetch_subscription(&url, Duration::from_secs(10))
        .await
        .map_err(|e| e.to_string())?;
    merge_nodes(&mut cfg.subscriptions[idx], nodes.clone());
    ConfigStore::new(config_path())
        .save(&cfg)
        .map_err(|e| e.to_string())?;
    Ok(nodes.len())
}

#[tauri::command]
pub async fn remove_subscription(id: String) -> Result<(), String> {
    let mut cfg = load_cfg()?;
    cfg.subscriptions.retain(|s| s.id != id);
    ConfigStore::new(config_path())
        .save(&cfg)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn generate_qrcode(server_id: String) -> Result<String, String> {
    let cfg = load_cfg()?;
    let server = cfg
        .servers
        .iter()
        .find(|s| s.id == server_id)
        .ok_or_else(|| format!("server not found: {server_id}"))?;
    let png = generate_qrcode_png(server).map_err(|e| e.to_string())?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

fn decode_base64_image(b64: &str) -> Result<Vec<u8>, String> {
    let b64 = b64.rsplit(',').next().unwrap_or(b64);
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn decode_qrcode_image(file_base64: String) -> Result<Server, String> {
    let bytes = decode_base64_image(&file_base64)?;
    decode_qrcode_png(&bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn capture_qrcode(frame_base64: String) -> Result<Server, String> {
    let bytes = decode_base64_image(&frame_base64)?;
    decode_qrcode_png(&bytes).map_err(|e| e.to_string())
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
    app: AppHandle,
    enabled: bool,
    bin: Option<String>,
) -> Result<(), String> {
    let mut manager = state.manager.lock().await;
    if enabled {
        if manager.is_running() {
            return Ok(());
        }
        tracing::info!("proxy enable requested");
        let cfg = load_cfg()?;
        if cfg.mode == ProxyMode::Local {
            return Err("本地模式为直连，无需开启代理；请切换到 仅本地端口 / PAC / 全局".into());
        }
        let resolved = resolve_singbox_bin(
            bin.or_else(|| cfg.singbox_bin.clone()).map(PathBuf::from),
            bundled_bin(&app),
        )
        .map_err(|_| "sing-box kernel not found; please use the bundled app".to_string())?;
        let mut pac_guard = state.pac.lock().await;
        if cfg.mode == ProxyMode::Pac && pac_guard.is_none() {
            let addr = format!("{}:{}", cfg.proxy.listen, cfg.proxy.pac_port)
                .parse::<SocketAddr>()
                .map_err(|e| e.to_string())?;
            let gfw = gfwlist_path(&app);
            let pac = Arc::new(RwLock::new(build_pac_with_gfwlist(
                &cfg,
                &load_gfw_rules(&gfw),
            )));
            let (server, tx) = PacServer::start(addr, pac).map_err(|e| e.to_string())?;
            *pac_guard = Some((server, tx));
        }
        drop(pac_guard);
        let sb_cfg = build_singbox_config(&cfg).map_err(|e| e.to_string())?;
        manager.start(&resolved, &sb_cfg).await.map_err(|e| {
            tracing::error!("sing-box start failed: {e}");
            e.to_string()
        })?;
        tracing::info!("sing-box started");
        *state.enabled.lock().await = true;
        let endpoints = endpoints_from_cfg(&cfg).map_err(|e| e.to_string())?;
        if let Ok(proxy) = default_proxy() {
            match proxy.apply(&cfg.mode, &endpoints) {
                Ok(()) => {
                    *state.warning.lock().await = None;
                }
                Err(e) => {
                    tracing::warn!("system proxy apply failed (degraded to manual): {e}");
                    *state.warning.lock().await =
                        Some(format!("系统代理设置失败，已降级为本地模式：{e}"));
                }
            }
        }
        Ok(())
    } else {
        tracing::info!("proxy disable requested");
        *state.enabled.lock().await = false;
        manager.stop().await.map_err(|e| e.to_string())?;
        tracing::info!("sing-box stopped");
        if let Ok(proxy) = default_proxy() {
            if let Err(e) = proxy.clear() {
                tracing::warn!("system proxy clear failed: {e}");
                *state.warning.lock().await = Some(format!("系统代理还原失败：{e}"));
            }
        }
        let mut pac_guard = state.pac.lock().await;
        if let Some((_, tx)) = pac_guard.take() {
            let _ = tx.send(true);
        }
        Ok(())
    }
}

#[tauri::command]
pub async fn parse_share_link(text: String) -> Result<Server, String> {
    core_parse_share_link(&text).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_traffic() -> Result<(u64, u64), String> {
    let cfg = load_cfg()?;
    let port = pappus_core::traffic::clash_api_port(cfg.proxy.mixed_port, cfg.proxy.pac_port);
    let t = pappus_core::traffic::fetch_traffic(port)
        .await
        .map_err(|e| e.to_string())?;
    Ok((t.up, t.down))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramState {
    pub mode: String,
    pub proxy_enabled: bool,
    pub system_proxy_consistent: Option<bool>,
    pub kernel_running: bool,
    pub kernel_last_exit: Option<i32>,
    pub server: Option<DiagramServer>,
    pub traffic: (u64, u64),
    pub recent_errors: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramServer {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub latency_ms: Option<u128>,
}

#[tauri::command]
pub async fn get_diagram_state(state: State<'_, AppState>) -> Result<DiagramState, String> {
    let cfg = load_cfg()?;
    let enabled = *state.enabled.lock().await;
    let (kernel_running, kernel_last_exit) = {
        let manager = state.manager.lock().await;
        (manager.is_running(), manager.last_exit())
    };
    let system_proxy_consistent = match endpoints_from_cfg(&cfg) {
        Ok(endpoints) => match default_proxy() {
            Ok(p) => p.matches(&cfg.mode, &endpoints).ok(),
            Err(_) => None,
        },
        Err(_) => None,
    };
    let server = cfg
        .servers
        .iter()
        .find(|s| Some(&s.id) == cfg.selected_server.as_ref())
        .map(|s| DiagramServer {
            name: s.name.clone(),
            host: s.host.clone(),
            port: s.port,
            latency_ms: None,
        });
    let server = match server {
        Some(mut s) => {
            s.latency_ms =
                pappus_core::server::test_latency(&s.host, s.port, Duration::from_secs(2))
                    .await
                    .ok()
                    .map(|d| d.as_millis());
            Some(s)
        }
        None => None,
    };
    let traffic = pappus_core::traffic::fetch_traffic(pappus_core::traffic::clash_api_port(
        cfg.proxy.mixed_port,
        cfg.proxy.pac_port,
    ))
    .await
    .unwrap_or_default();
    let recent_errors = {
        let ring = state.logs.ring.read().map_err(|e| e.to_string())?;
        ring.iter()
            .rev()
            .filter(|l| l.contains("ERROR") || l.contains("FATAL"))
            .take(5)
            .cloned()
            .collect()
    };
    Ok(DiagramState {
        mode: mode_string(&cfg.mode),
        proxy_enabled: enabled,
        system_proxy_consistent,
        kernel_running,
        kernel_last_exit,
        server,
        traffic: (traffic.up, traffic.down),
        recent_errors,
    })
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
        theme: serde_json::to_value(cfg.theme)
            .ok()
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_else(|| "system".into()),
        subscriptions_auto_refresh_hours: cfg.subscriptions_auto_refresh_hours,
    })
}

#[tauri::command]
pub async fn update_settings(
    state: State<'_, AppState>,
    app: AppHandle,
    settings: SettingsPayload,
) -> Result<(), String> {
    let mut cfg = load_cfg()?;
    cfg.mode = match settings.mode.as_str() {
        "global" => ProxyMode::Global,
        "pac" => ProxyMode::Pac,
        "manual" => ProxyMode::Manual,
        _ => ProxyMode::Local,
    };
    cfg.proxy.mixed_port = settings.mixed_port;
    cfg.proxy.pac_port = settings.pac_port;
    cfg.proxy.listen = settings.listen;
    cfg.proxy.udp = settings.udp;
    cfg.pac.use_gfwlist = settings.use_gfwlist;
    cfg.pac.custom_rules = settings.custom_rules;
    cfg.i18n = settings.language;
    cfg.logs.level = settings.log_level;
    cfg.theme = match settings.theme.as_str() {
        "light" => Theme::Light,
        "dark" => Theme::Dark,
        _ => Theme::System,
    };
    cfg.subscriptions_auto_refresh_hours = settings.subscriptions_auto_refresh_hours;
    ConfigStore::new(config_path())
        .save(&cfg)
        .map_err(|e| e.to_string())?;
    // 设置变更后，若 PAC 模式且代理运行中，重启 PAC 服务以加载最新规则
    if cfg.mode == ProxyMode::Pac {
        let manager = state.manager.lock().await;
        if manager.is_running() {
            let mut pac_guard = state.pac.lock().await;
            if let Some((_, tx)) = pac_guard.take() {
                let _ = tx.send(true);
                tokio::time::sleep(Duration::from_millis(150)).await;
            }
            let addr = format!("{}:{}", cfg.proxy.listen, cfg.proxy.pac_port)
                .parse::<SocketAddr>()
                .map_err(|e| e.to_string())?;
            let gfw = gfwlist_path(&app);
            let pac = Arc::new(RwLock::new(build_pac_with_gfwlist(
                &cfg,
                &load_gfw_rules(&gfw),
            )));
            let (server, tx) = PacServer::start(addr, pac).map_err(|e| e.to_string())?;
            *pac_guard = Some((server, tx));
        }
    }
    tray::refresh_tray_servers(&app);
    Ok(())
}

#[tauri::command]
pub async fn set_mode(
    state: State<'_, AppState>,
    app: AppHandle,
    mode: String,
) -> Result<(), String> {
    let mut cfg = load_cfg()?;
    let new_mode = match mode.as_str() {
        "global" => ProxyMode::Global,
        "pac" => ProxyMode::Pac,
        "manual" => ProxyMode::Manual,
        _ => ProxyMode::Local,
    };
    cfg.mode = new_mode;
    ConfigStore::new(config_path())
        .save(&cfg)
        .map_err(|e| e.to_string())?;
    let mut manager = state.manager.lock().await;
    let endpoints = endpoints_from_cfg(&cfg).map_err(|e| e.to_string())?;

    // 1) 管理 PAC 服务（仅内核运行时提供）
    let mut pac_guard = state.pac.lock().await;
    if new_mode == ProxyMode::Pac {
        if let Some((_, tx)) = pac_guard.take() {
            let _ = tx.send(true);
            // 等旧监听端口释放，避免新服务绑定冲突
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        if manager.is_running() {
            let gfw = gfwlist_path(&app);
            let addr = format!("{}:{}", cfg.proxy.listen, cfg.proxy.pac_port)
                .parse::<SocketAddr>()
                .map_err(|e| e.to_string())?;
            let pac = Arc::new(RwLock::new(build_pac_with_gfwlist(
                &cfg,
                &load_gfw_rules(&gfw),
            )));
            let (server, tx) = PacServer::start(addr, pac).map_err(|e| e.to_string())?;
            *pac_guard = Some((server, tx));
        }
    } else if pac_guard.is_some() {
        if let Some((_, tx)) = pac_guard.take() {
            let _ = tx.send(true);
        }
    }
    drop(pac_guard);

    // 2) 系统代理始终按目标模式对齐（与内核是否运行无关），apply 内部先清理再设置
    if new_mode == ProxyMode::Local {
        tracing::info!("switch to local(direct): stopping kernel and clearing system proxy");
        *state.enabled.lock().await = false;
        manager.stop().await.map_err(|e| e.to_string())?;
        if let Ok(proxy) = default_proxy() {
            let _ = proxy.clear();
        }
        *state.warning.lock().await = None;
    } else if new_mode == ProxyMode::Manual {
        if let Ok(proxy) = default_proxy() {
            if let Err(e) = proxy.clear() {
                tracing::warn!("system proxy clear failed: {e}");
            }
        }
        *state.warning.lock().await = None;
    } else if let Ok(proxy) = default_proxy() {
        match proxy.apply(&new_mode, &endpoints) {
            Ok(()) => {
                *state.warning.lock().await = None;
            }
            Err(e) => {
                tracing::warn!("system proxy apply failed (degraded to manual): {e}");
                *state.warning.lock().await =
                    Some(format!("系统代理设置失败，已降级为本地模式：{e}"));
            }
        }
    }
    tray::refresh_tray_servers(&app);
    Ok(())
}
