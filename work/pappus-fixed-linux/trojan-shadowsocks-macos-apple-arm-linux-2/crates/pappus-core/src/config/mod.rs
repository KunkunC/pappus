pub mod model;
pub mod store;

use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("PAPPUS_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    #[cfg(target_os = "macos")]
    let base = PathBuf::from(home).join("Library/Application Support");
    #[cfg(not(target_os = "macos"))]
    let base = PathBuf::from(home).join(".config");
    base.join("pappus")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn lock_path() -> PathBuf {
    config_dir().join("pappus.lock")
}
