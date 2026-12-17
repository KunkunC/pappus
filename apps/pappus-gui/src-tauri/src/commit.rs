use crate::commands::{bundled_bin, load_cfg, AppState};
use crate::tray;
use pappus_core::backend::binary::resolve_singbox_bin;
use pappus_core::backend::config::build_singbox_config;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::{
    config_path,
    model::{AppConfig, ProxyMode},
    store::{validate, ConfigStore},
};
use pappus_core::pac::{load_gfwlist, PacServer};
use pappus_core::runtime::{build_pac_with_gfwlist, endpoints_from_cfg};
use pappus_core::system_proxy::default_proxy;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tauri::{AppHandle, Manager};

fn managed(cfg: &AppConfig) -> bool {
    matches!(cfg.mode, ProxyMode::Pac | ProxyMode::Global)
}

pub fn binary<R: tauri::Runtime>(app: &AppHandle<R>, cfg: &AppConfig) -> Result<PathBuf, String> {
    resolve_singbox_bin(cfg.singbox_bin.clone().map(PathBuf::from), bundled_bin(app))
        .map_err(|e| e.to_string())
}

pub async fn stop_pac(state: &AppState) {
    if let Some((_, tx)) = state.pac.lock().await.take() {
        let _ = tx.send(true);
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
}

async fn start_pac<R: tauri::Runtime>(
    state: &AppState,
    app: &AppHandle<R>,
    cfg: &AppConfig,
) -> Result<(), String> {
    if cfg.mode != ProxyMode::Pac {
        return Ok(());
    }
    let addr = endpoints_from_cfg(cfg).map_err(|e| e.to_string())?.pac;
    let rules = if cfg.pac.use_gfwlist {
        app.path()
            .resolve(
                "resources/gfwlist.txt",
                tauri::path::BaseDirectory::Resource,
            )
            .ok()
            .and_then(|p| load_gfwlist(&p).ok())
            .unwrap_or_default()
    } else {
        Default::default()
    };
    let pac = Arc::new(RwLock::new(build_pac_with_gfwlist(cfg, &rules)));
    *state.pac.lock().await = Some(PacServer::start(addr, pac).map_err(|e| e.to_string())?);
    Ok(())
}

async fn system(state: &AppState, old: Option<&AppConfig>, new: Option<&AppConfig>) {
    let result = if let Some(cfg) = new.filter(|c| managed(c)) {
        default_proxy().map_err(|e| e.to_string()).and_then(|p| {
            let endpoints = endpoints_from_cfg(cfg).map_err(|e| e.to_string())?;
            p.apply(&cfg.mode, &endpoints).map_err(|e| e.to_string())
        })
    } else if old.is_some_and(managed) {
        default_proxy()
            .and_then(|p| p.clear())
            .map_err(|e| e.to_string())
    } else {
        Ok(())
    };
    *state.warning.lock().await = result.err().map(|e| format!("系统代理设置失败 · {e}"));
}

pub async fn disable(state: &AppState, manager: &mut CoreManager, cfg: &AppConfig) {
    *state.enabled.lock().await = false;
    let _ = manager.stop().await;
    stop_pac(state).await;
    system(state, Some(cfg), None).await;
}

pub async fn toggle<R: tauri::Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    enabled: bool,
    bin: Option<String>,
) -> Result<(), String> {
    let mut manager = state.manager.lock().await;
    let mut cfg = load_cfg()?;
    if enabled && !manager.is_running() {
        if cfg.mode == ProxyMode::Local {
            return Err("请选择仅本地端口、PAC 或全局模式".into());
        }
        if bin.is_some() {
            cfg.singbox_bin = bin;
        }
        let sb = build_singbox_config(&cfg).map_err(|e| e.to_string())?;
        let bin = binary(app, &cfg)?;
        start_pac(state, app, &cfg).await?;
        if let Err(e) = manager.start_ready(&bin, &sb).await {
            stop_pac(state).await;
            return Err(e.to_string());
        }
        *state.enabled.lock().await = true;
        system(state, None, Some(&cfg)).await;
    } else if !enabled && manager.is_running() {
        disable(state, &mut manager, &cfg).await;
    }
    drop(manager);
    tray::refresh_tray_servers(app);
    Ok(())
}

// All GUI writes share the same lock as the watchdog. Never hold it across
// downloads. A failed change must not publish the proposed node as active.
pub async fn change<T, R: tauri::Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    edit: impl FnOnce(&mut AppConfig) -> Result<T, String>,
) -> Result<T, String> {
    let mut manager = state.manager.lock().await;
    let old = load_cfg()?;
    let mut cfg = old.clone();
    let result = edit(&mut cfg)?;
    cfg.clear_missing_selection();
    validate(&cfg).map_err(|e| e.to_string())?;
    let store = ConfigStore::new(config_path());
    let save = || store.save(&cfg).map_err(|e| e.to_string());
    if !manager.is_running() {
        save()?;
    } else if cfg.mode == ProxyMode::Local {
        save()?;
        disable(state, &mut manager, &old).await;
    } else {
        if cfg.selected_server.is_none() {
            return Err("active node removed".into());
        }
        let previous = build_singbox_config(&old).map_err(|e| e.to_string())?;
        let next = build_singbox_config(&cfg).map_err(|e| e.to_string())?;
        let restart = next != previous;
        let routing = old.mode != cfg.mode || old.proxy != cfg.proxy;
        let repac = routing || (cfg.mode == ProxyMode::Pac && cfg.pac != old.pac);
        let bin = binary(app, &cfg)?;
        let attempt = async {
            if repac {
                stop_pac(state).await;
            }
            if restart {
                manager.stop().await.map_err(|e| e.to_string())?;
                manager
                    .start_ready(&bin, &next)
                    .await
                    .map_err(|e| e.to_string())?;
            }
            if repac {
                start_pac(state, app, &cfg).await?;
            }
            save()
        }
        .await;
        if let Err(e) = attempt {
            let mut restored = true;
            if repac {
                stop_pac(state).await;
            }
            if restart {
                let _ = manager.stop().await;
                restored = manager.start_ready(&bin, &previous).await.is_ok();
            }
            if repac && start_pac(state, app, &old).await.is_err() {
                restored = false;
            }
            if !restored {
                disable(state, &mut manager, &old).await;
                *state.warning.lock().await = Some("恢复原连接失败，代理已停止".into());
            }
            return Err(e);
        }
        if routing {
            system(state, Some(&old), Some(&cfg)).await;
        }
    }
    drop(manager);
    tray::refresh_tray_servers(app);
    Ok(result)
}
