use crate::commit::{change, toggle};
use base64::Engine as _;
use pappus_core::backend::binary::{kernel_info, resolve_singbox_bin, KernelInfo};
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::config_path;
use pappus_core::config::model::{AppConfig, ProxyMode, Server, Subscription, Theme};
use pappus_core::config::store::ConfigStore;
use pappus_core::logging::LogHandle;
use pappus_core::pac::PacServer;
use pappus_core::qrcode::{decode_qrcode_png, generate_qrcode_png};
use pappus_core::runtime::endpoints_from_cfg;
use pappus_core::server::{
    add_server as core_add_server, remove_server as core_remove_server,
    select_server as core_select_server, update_server as core_update_server,
};
use pappus_core::share_link::parse_share_link as core_parse_share_link;
use pappus_core::subscription::{apply_feed, fetch_feed, subscription_url};
use pappus_core::system_proxy::default_proxy;
use serde::{Deserialize, Serialize};

use std::path::PathBuf;

use std::time::Duration;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager, State};
use tokio::sync::watch;
use tokio::sync::Mutex;
use uuid::Uuid;

use tauri::Emitter;

/// 系统代理自动对账：代理开启且处于 PAC/全局模式时，定期检查系统代理是否仍匹配，
/// 被系统/其他软件清掉后自动重新应用，避免"用着用着失效"。
pub async fn reconcile_system_proxy(state: &AppState) {
    let manager = state.manager.lock().await;
    let cfg = match load_cfg() {
        Ok(c) => c,
        Err(_) => return,
    };
    if cfg.mode == ProxyMode::Local || cfg.mode == ProxyMode::Manual {
        return;
    }
    if !manager.is_running() {
        return;
    }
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

pub async fn refresh_due_subscriptions(app: &AppHandle) {
    let Ok(cfg) = load_cfg() else { return };
    for sub in &cfg.subscriptions {
        if pappus_core::subscription::is_due(sub, cfg.subscriptions_auto_refresh_hours) {
            let state = app.state::<AppState>();
            match refresh(app, &state, sub).await {
                Ok(_) => {
                    let _ = app.emit("pappus-state", ());
                }
                Err(e) => tracing::warn!(error=%e,"auto refresh failed"),
            }
        }
    }
}

// Only provider host and display fields go to the subscription list.
fn public_sub(mut sub: Subscription) -> Subscription {
    sub.url = subscription_url(&sub.url)
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .unwrap_or_default();
    for n in &mut sub.nodes {
        n.password.clear();
        n.uuid = None;
        n.obfs_password = None;
        n.ws_path = None;
        n.grpc_service_name = None;
    }
    sub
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

pub(crate) fn bundled_bin<R: tauri::Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path()
        .resolve("resources/sing-box/sing-box", BaseDirectory::Resource)
        .ok()
        .filter(|p| p.exists())
}

#[tauri::command]
pub async fn get_state<R: tauri::Runtime>(
    state: State<'_, AppState>,
    app: AppHandle<R>,
) -> Result<StateView, String> {
    let manager = state.manager.lock().await;
    let cfg = load_cfg()?;
    let kernel = resolve_singbox_bin(
        cfg.singbox_bin.clone().map(PathBuf::from),
        bundled_bin(&app),
    )
    .and_then(|bin| kernel_info(&bin, "bundled"))
    .ok();
    Ok(StateView {
        servers: cfg.servers.clone(),
        subscriptions: cfg.subscriptions.into_iter().map(public_sub).collect(),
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
    Ok(load_cfg()?
        .subscriptions
        .into_iter()
        .map(public_sub)
        .collect())
}

#[tauri::command]
pub async fn add_subscription<R: tauri::Runtime>(
    state: State<'_, AppState>,
    app: AppHandle<R>,
    name: String,
    url: String,
) -> Result<Subscription, String> {
    let url = subscription_url(&url).map_err(|e| e.to_string())?;
    let label = if name.trim().is_empty() {
        url.host_str().unwrap_or_default().to_owned()
    } else {
        name.trim().to_owned()
    };
    let url = url.to_string();
    if load_cfg()?.subscriptions.iter().any(|s| s.url == url) {
        return Err("duplicate subscription".into());
    }
    let feed = fetch_feed(&url, Duration::from_secs(20))
        .await
        .map_err(|e| e.to_string())?;
    change(&app, &state, move |cfg| {
        if cfg.subscriptions.iter().any(|s| s.url == url) {
            return Err("duplicate subscription".into());
        }
        let mut sub = Subscription {
            id: Uuid::new_v4().to_string(),
            name: label,
            url,
            nodes: Vec::new(),
            updated_at: None,
            usage: None,
            skipped: 0,
        };
        apply_feed(&mut sub, feed);
        if cfg.selected_server.is_none() {
            cfg.selected_server = sub.nodes.first().map(|n| n.id.clone());
        }
        cfg.subscriptions.push(sub.clone());
        Ok(public_sub(sub))
    })
    .await
}

#[tauri::command]
pub async fn edit_subscription<R: tauri::Runtime>(
    state: State<'_, AppState>,
    app: AppHandle<R>,
    id: String,
    name: String,
    url: String,
) -> Result<(), String> {
    let original = load_cfg()?
        .subscriptions
        .into_iter()
        .find(|s| s.id == id)
        .ok_or("subscription not found")?;
    let replacement = if url.trim().is_empty() {
        None
    } else {
        let url = subscription_url(&url)
            .map_err(|e| e.to_string())?
            .to_string();
        let feed = fetch_feed(&url, Duration::from_secs(20))
            .await
            .map_err(|e| e.to_string())?;
        Some((url, feed))
    };
    change(&app, &state, move |cfg| {
        if let Some((url, _)) = &replacement {
            if cfg
                .subscriptions
                .iter()
                .any(|s| s.id != id && &s.url == url)
            {
                return Err("duplicate subscription".into());
            }
        }
        let sub = cfg
            .subscriptions
            .iter_mut()
            .find(|s| **s == original)
            .ok_or("subscription changed")?;
        if let Some((url, feed)) = replacement {
            sub.url = url;
            apply_feed(sub, feed);
        }
        if !name.trim().is_empty() {
            sub.name = name.trim().into();
        }
        Ok(())
    })
    .await
}

async fn refresh<R: tauri::Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    original: &Subscription,
) -> Result<usize, String> {
    let feed = fetch_feed(&original.url, Duration::from_secs(20))
        .await
        .map_err(|e| e.to_string())?;
    change(app, state, move |cfg| {
        let sub = cfg
            .subscriptions
            .iter_mut()
            .find(|s| s.id == original.id && *s == original)
            .ok_or("subscription changed")?;
        apply_feed(sub, feed);
        Ok(sub.nodes.len())
    })
    .await
}

#[tauri::command]
pub async fn refresh_subscription<R: tauri::Runtime>(
    state: State<'_, AppState>,
    app: AppHandle<R>,
    id: String,
) -> Result<usize, String> {
    let cfg = load_cfg()?;
    let sub = cfg
        .subscriptions
        .iter()
        .find(|s| s.id == id)
        .ok_or("subscription not found")?;
    refresh(&app, &state, sub).await
}

#[tauri::command]
pub async fn remove_subscription<R: tauri::Runtime>(
    state: State<'_, AppState>,
    app: AppHandle<R>,
    id: String,
) -> Result<(), String> {
    change(&app, &state, |cfg| {
        cfg.subscriptions.retain(|s| s.id != id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn generate_qrcode(server_id: String) -> Result<String, String> {
    let cfg = load_cfg()?;
    let server = cfg
        .all_servers()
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
pub async fn add_server(
    state: State<'_, AppState>,
    app: AppHandle,
    server: Server,
) -> Result<Server, String> {
    change(&app, &state, |cfg| {
        core_add_server(cfg, server).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn update_server(
    state: State<'_, AppState>,
    app: AppHandle,
    server: Server,
) -> Result<(), String> {
    change(&app, &state, |cfg| {
        core_update_server(cfg, server).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn remove_server(
    state: State<'_, AppState>,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    change(&app, &state, |cfg| {
        core_remove_server(cfg, &id).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn select_server<R: tauri::Runtime>(
    state: State<'_, AppState>,
    app: AppHandle<R>,
    id: String,
) -> Result<(), String> {
    change(&app, &state, |cfg| {
        core_select_server(cfg, &id).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn set_proxy_enabled<R: tauri::Runtime>(
    state: State<'_, AppState>,
    app: AppHandle<R>,
    enabled: bool,
    bin: Option<String>,
) -> Result<(), String> {
    toggle(&app, &state, enabled, bin).await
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
    let system_proxy_consistent =
        if !kernel_running || !matches!(cfg.mode, ProxyMode::Pac | ProxyMode::Global) {
            None
        } else {
            match endpoints_from_cfg(&cfg) {
                Ok(endpoints) => match default_proxy() {
                    Ok(p) => p.matches(&cfg.mode, &endpoints).ok(),
                    Err(_) => None,
                },
                Err(_) => None,
            }
        };
    let server = pappus_core::server::selected_server(&cfg).map(|s| DiagramServer {
        name: s.name.clone(),
        host: s.host.clone(),
        port: s.port,
        latency_ms: None,
    });
    let server = match server {
        Some(mut s) if kernel_running => {
            s.latency_ms =
                pappus_core::server::test_latency(&s.host, s.port, Duration::from_secs(2))
                    .await
                    .ok()
                    .map(|d| d.as_millis());
            Some(s)
        }
        other => other,
    };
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

        recent_errors,
    })
}

#[tauri::command]
pub async fn test_latency(state: State<'_, AppState>, id: String) -> Result<u128, String> {
    let _ = &state;
    let cfg = load_cfg()?;
    let server = cfg
        .all_servers()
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
pub async fn set_locale(
    state: State<'_, AppState>,
    app: AppHandle,
    locale: String,
) -> Result<(), String> {
    change(&app, &state, |cfg| {
        cfg.i18n = locale;
        Ok(())
    })
    .await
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
    change(&app, &state, |cfg| {
        if settings
            .custom_rules
            .iter()
            .any(|r| pappus_core::pac::parse_user_rule(r).is_err())
        {
            return Err("invalid PAC rule".into());
        }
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
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn set_mode(
    state: State<'_, AppState>,
    app: AppHandle,
    mode: String,
) -> Result<(), String> {
    change(&app, &state, |cfg| {
        cfg.mode = match mode.as_str() {
            "local" => ProxyMode::Local,
            "global" => ProxyMode::Global,
            "manual" => ProxyMode::Manual,
            "pac" => ProxyMode::Pac,
            _ => return Err("invalid mode".into()),
        };
        Ok(())
    })
    .await
}
