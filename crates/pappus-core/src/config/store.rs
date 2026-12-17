use super::model::AppConfig;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid config: {0}")]
    Invalid(String),
}

pub struct ConfigStore {
    pub path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self) -> Result<AppConfig, ConfigError> {
        if !self.path.exists() {
            return Ok(AppConfig::default());
        }
        let raw = fs::read_to_string(&self.path)?;
        let mut cfg: AppConfig = match serde_json::from_str(&raw) {
            Ok(c) => c,
            Err(_) => {
                let backup = self.path.with_extension("json.bak");
                let _ = fs::copy(&self.path, &backup);
                AppConfig::default()
            }
        };
        // Old clients stored imported links with an empty id. Keep reads deterministic
        // until the next save, including when the same endpoint is in two feeds.
        for sub in &mut cfg.subscriptions {
            for (index, node) in sub.nodes.iter_mut().enumerate() {
                if node.id.is_empty() {
                    node.id = format!("{}-{index}", sub.id);
                }
                if node.name.trim().is_empty() {
                    node.name = node.host.clone();
                }
            }
        }
        validate(&cfg)?;
        Ok(cfg)
    }

    pub fn save(&self, cfg: &AppConfig) -> Result<(), ConfigError> {
        validate(cfg)?;
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        // Configuration contains provider tokens and node credentials.
        use std::io::Write;
        let mut tmp = tempfile::NamedTempFile::new_in(
            self.path
                .parent()
                .unwrap_or_else(|| std::path::Path::new(".")),
        )?;
        tmp.write_all(&serde_json::to_vec_pretty(cfg)?)?;
        tmp.persist(&self.path).map_err(|e| e.error)?;
        Ok(())
    }
}

pub fn validate(cfg: &AppConfig) -> Result<(), ConfigError> {
    if cfg.proxy.mixed_port == 0 || cfg.proxy.pac_port == 0 {
        return Err(ConfigError::Invalid("port must be 1..65535".into()));
    }
    if cfg.proxy.mixed_port == cfg.proxy.pac_port {
        return Err(ConfigError::Invalid(
            "mixed_port and pac_port must differ".into(),
        ));
    }
    if cfg.proxy.listen.parse::<std::net::IpAddr>().is_err() {
        return Err(ConfigError::Invalid(
            "listen must be a valid IP address".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::config_dir;
    use crate::config::model::AppConfig;

    #[test]
    fn default_ports() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.proxy.mixed_port, 1080);
        assert_eq!(cfg.proxy.pac_port, 8090);
        assert_eq!(cfg.mode, crate::config::model::ProxyMode::Local);
    }

    #[test]
    fn roundtrip_preserves_config() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let store = ConfigStore::new(path.clone());
        let mut cfg = AppConfig::default();
        cfg.proxy.mixed_port = 1234;
        store.save(&cfg).unwrap();
        assert!(!path.with_extension("json.tmp").exists());
        assert_eq!(store.load().unwrap(), cfg);
    }

    #[test]
    fn corrupt_config_is_backed_up_and_rebuilt() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, "not json {").unwrap();
        let store = ConfigStore::new(path.clone());
        let cfg = store.load().unwrap();
        assert_eq!(cfg, AppConfig::default());
        assert!(path.with_extension("json.bak").exists());
    }

    #[test]
    fn same_ports_rejected() {
        let mut cfg = AppConfig::default();
        cfg.proxy.pac_port = cfg.proxy.mixed_port;
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path().join("config.json"));
        assert!(store.save(&cfg).is_err());
    }

    #[test]
    fn singbox_bin_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path().join("config.json"));
        let mut cfg = AppConfig::default();
        cfg.singbox_bin = Some("/opt/sing-box".into());
        store.save(&cfg).unwrap();
        assert_eq!(
            store.load().unwrap().singbox_bin.as_deref(),
            Some("/opt/sing-box")
        );
    }

    #[test]
    fn theme_default_and_roundtrip() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.theme, crate::config::model::Theme::System);
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path().join("config.json"));
        let mut cfg = AppConfig::default();
        cfg.theme = crate::config::model::Theme::Dark;
        store.save(&cfg).unwrap();
        assert_eq!(
            store.load().unwrap().theme,
            crate::config::model::Theme::Dark
        );
    }

    #[test]
    fn config_dir_respects_env() {
        std::env::set_var("PAPPUS_CONFIG_DIR", "/tmp/pappus-test-dir");
        assert_eq!(
            config_dir(),
            std::path::PathBuf::from("/tmp/pappus-test-dir")
        );
        std::env::remove_var("PAPPUS_CONFIG_DIR");
    }
}
