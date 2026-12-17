#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod commit;
mod tray;

use commands::AppState;
use pappus_core::backend::config::build_singbox_config;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::store::ConfigStore;
use pappus_core::config::{config_dir, config_path, lock_path};
use pappus_core::logging::init_logging;

use std::time::{Duration, Instant};
use tauri::{Emitter, Manager, RunEvent};

fn main() {
    let store = ConfigStore::new(config_path());
    let cfg = store.load().unwrap_or_default();
    let logs = init_logging(&cfg.logs, &config_dir().join("logs"));
    let mut manager = CoreManager::new();
    if let Err(e) = manager.acquire_lock(&lock_path()) {
        tracing::error!("Pappus unavailable: {e}");
        return;
    }
    manager.cleanup_stale_kernels();
    tauri::Builder::default()
        .manage(AppState {
            manager: tokio::sync::Mutex::new(manager),
            logs,
            pac: tokio::sync::Mutex::new(None),
            warning: tokio::sync::Mutex::new(None),
            enabled: tokio::sync::Mutex::new(false),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::get_subscriptions,
            commands::add_subscription,
            commands::edit_subscription,
            commands::refresh_subscription,
            commands::remove_subscription,
            commands::add_server,
            commands::update_server,
            commands::remove_server,
            commands::select_server,
            commands::set_proxy_enabled,
            commands::test_latency,
            commands::generate_qrcode,
            commands::decode_qrcode_image,
            commands::capture_qrcode,
            commands::get_logs,
            commands::clear_logs,
            commands::parse_share_link,
            commands::set_locale,
            commands::get_traffic,
            commands::get_diagram_state,
            commands::get_settings,
            commands::update_settings,
            commands::set_mode,
        ])
        .setup(|app| {
            tray::build_tray(app.handle())?;
            tray::refresh_tray_servers(app.handle());
            // 系统代理自动对账：每 20 秒检查一次
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut tick = tokio::time::interval(std::time::Duration::from_secs(20));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                loop {
                    tick.tick().await;
                    let app2 = handle.clone();
                    let state = app2.state::<AppState>();
                    commands::reconcile_system_proxy(&state).await;
                }
            });
            // 内核看护：子进程意外退出时自动重启（带退避），并同步状态
            let watch_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut restarts: Vec<Instant> = Vec::new();
                loop {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    let app2 = watch_handle.clone();
                    let state = app2.state::<AppState>();
                    let enabled = *state.enabled.lock().await;
                    if !enabled {
                        continue;
                    }
                    let mut manager = state.manager.lock().await;
                    if let Some(code) = manager.try_reap().await {
                        tracing::warn!(code, "sing-box exited unexpectedly, restarting");
                        restarts.retain(|t| t.elapsed() < Duration::from_secs(30));
                        restarts.push(Instant::now());
                        if let Ok(cfg) = commands::load_cfg() {
                            let mut recovered = false;
                            if restarts.len() <= 3 {
                                if let (Ok(bin), Ok(sb)) =
                                    (commit::binary(&app2, &cfg), build_singbox_config(&cfg))
                                {
                                    recovered = manager.start_ready(&bin, &sb).await.is_ok();
                                }
                            }
                            if !recovered {
                                commit::disable(&state, &mut manager, &cfg).await;
                                *state.warning.lock().await =
                                    Some("内核异常退出，已停用代理".into());
                            }
                        }
                        drop(manager);
                        tray::refresh_tray_servers(&app2);
                        let _ = app2.emit("pappus-state", ());
                    }
                }
            });
            let auto = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    commands::refresh_due_subscriptions(&auto).await;
                    tokio::time::sleep(Duration::from_secs(900)).await;
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::ExitRequested { .. } = event {
                cleanup_on_exit(app);
            }
        });
}

fn cleanup_on_exit(app: &tauri::AppHandle) {
    tracing::info!("app exit: stopping kernel, pac server and restoring system proxy");
    let state = app.state::<AppState>();
    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        rt.block_on(async {
            let mut manager = state.manager.lock().await;
            if manager.is_running() {
                if let Ok(cfg) = commands::load_cfg() {
                    commit::disable(&state, &mut manager, &cfg).await;
                } else {
                    let _ = manager.stop().await;
                }
            }
        });
    }
}

#[cfg(test)]
mod subscription_test;
