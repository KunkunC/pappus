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

pub fn build_pac_with_gfwlist(cfg: &AppConfig, gfwlist: &crate::pac::GfwRules) -> String {
    let rules: Vec<crate::pac::Rule> = cfg
        .pac
        .custom_rules
        .iter()
        .filter_map(|r| crate::pac::parse_user_rule(r).ok())
        .collect();
    crate::pac::build_pac("127.0.0.1", cfg.proxy.mixed_port, gfwlist, &rules)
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
        Self {
            cfg,
            manager: CoreManager::new(),
            proxy,
            gfwlist_path: None,
            pac_server: None,
        }
    }

    pub fn with_gfwlist(mut self, path: std::path::PathBuf) -> Self {
        self.gfwlist_path = Some(path);
        self
    }

    fn current_pac(&self) -> Arc<RwLock<String>> {
        let mut gfwlist = crate::pac::GfwRules::default();
        if self.cfg.pac.use_gfwlist {
            if let Some(path) = &self.gfwlist_path {
                if let Ok(rules) = crate::pac::load_gfwlist(path) {
                    gfwlist = rules;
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

    pub fn start_pac_if_needed(&mut self) -> Result<(), RuntimeError> {
        if self.cfg.mode == ProxyMode::Pac && self.pac_server.is_none() {
            let addr: SocketAddr = format!("{}:{}", self.cfg.proxy.listen, self.cfg.proxy.pac_port)
                .parse()
                .map_err(|_| RuntimeError::Backend("invalid pac address".into()))?;
            let (server, tx) = PacServer::start(addr, self.current_pac())
                .map_err(|e| RuntimeError::Backend(e.to_string()))?;
            self.pac_server = Some((server, tx));
        }
        Ok(())
    }

    pub async fn start(&mut self, singbox_bin: &Path) -> Result<(), RuntimeError> {
        self.start_pac_if_needed()?;
        let sb_cfg =
            build_singbox_config(&self.cfg).map_err(|e| RuntimeError::Backend(e.to_string()))?;
        self.manager
            .start(singbox_bin, &sb_cfg)
            .await
            .map_err(|e| RuntimeError::Backend(e.to_string()))?;
        let endpoints = endpoints_from_cfg(&self.cfg)?;
        if let Err(e) = self.proxy.apply(&self.cfg.mode, &endpoints) {
            eprintln!("system proxy apply failed (fallback to manual): {e}");
        }
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<(), RuntimeError> {
        self.manager
            .stop()
            .await
            .map_err(|e| RuntimeError::Backend(e.to_string()))?;
        self.stop_proxy_side().await;
        Ok(())
    }

    pub async fn run_supervised(
        &mut self,
        singbox_bin: &Path,
        stop: watch::Receiver<bool>,
    ) -> Result<(), RuntimeError> {
        self.start_pac_if_needed()?;
        let sb_cfg =
            build_singbox_config(&self.cfg).map_err(|e| RuntimeError::Backend(e.to_string()))?;
        let endpoints = endpoints_from_cfg(&self.cfg)?;
        if let Err(e) = self.proxy.apply(&self.cfg.mode, &endpoints) {
            eprintln!("system proxy apply failed (fallback to manual): {e}");
        }
        let res = self
            .manager
            .run_supervised(singbox_bin, &sb_cfg, stop)
            .await
            .map_err(|e| RuntimeError::Backend(e.to_string()));
        self.stop_proxy_side().await;
        res
    }

    async fn stop_proxy_side(&mut self) {
        if let Some((_, tx)) = self.pac_server.take() {
            let _ = tx.send(true);
        }
        let _ = self.proxy.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::{AppConfig, ProxyMode};
    use crate::system_proxy::NoopProxy;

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
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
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
            insecure: false,
            ..Default::default()
        };
        cfg.servers.push(server);
        cfg.selected_server = Some("abc".into());
        let mut rt = ProxyRuntime::new(cfg, Box::new(NoopProxy));
        rt.manager
            .acquire_lock(&dir.path().join("pappus.lock"))
            .unwrap();
        rt.start(&stub).await.unwrap();
        assert!(rt.manager.is_running());
        rt.stop().await.unwrap();
        assert!(!rt.manager.is_running());
    }

    #[test]
    fn pac_with_gfwlist_injected() {
        let mut cfg = AppConfig::default();
        cfg.pac.custom_rules = vec!["DOMAIN-SUFFIX,github.com,PROXY".into()];
        let gfw = crate::pac::GfwRules {
            proxy: ["google.com".to_string()].into_iter().collect(),
            direct: std::collections::HashSet::new(),
        };
        let pac = build_pac_with_gfwlist(&cfg, &gfw);
        assert!(pac.contains("github.com"));
        assert!(pac.contains("\"google.com\":1"));
    }
}
