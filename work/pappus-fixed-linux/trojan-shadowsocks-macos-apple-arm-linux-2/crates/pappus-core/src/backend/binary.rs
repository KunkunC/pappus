use serde::Serialize;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BinResolveError {
    #[error("no sing-box binary found; configure singbox_bin or bundle the kernel")]
    NotFound,
    #[error("kernel info failed: {0}")]
    Other(String),
}

pub fn resolve_singbox_bin(
    explicit: Option<PathBuf>,
    bundled: Option<PathBuf>,
) -> Result<PathBuf, BinResolveError> {
    if let Some(p) = explicit {
        if p.exists() {
            return Ok(p);
        }
    }
    if let Some(p) = bundled {
        if p.exists() {
            return Ok(p);
        }
    }
    Err(BinResolveError::NotFound)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KernelInfo {
    pub version: String,
    pub arch: String,
    pub source: String,
}

pub fn kernel_info(bin: &Path, source: &str) -> Result<KernelInfo, BinResolveError> {
    let out = std::process::Command::new(bin)
        .arg("version")
        .output()
        .map_err(|e| BinResolveError::Other(e.to_string()))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    let first = lines.next().unwrap_or("").to_string();
    let version = first
        .strip_prefix("sing-box version ")
        .unwrap_or(&first)
        .trim()
        .to_string();
    let env_line = lines
        .find(|l| l.starts_with("Environment:"))
        .unwrap_or("")
        .to_string();
    let arch = env_line
        .split_whitespace()
        .find(|w| w.contains('/'))
        .unwrap_or("unknown")
        .to_string();
    Ok(KernelInfo {
        version,
        arch,
        source: source.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_prefers_explicit_then_bundled() {
        let dir = tempfile::tempdir().unwrap();
        let bundled = dir.path().join("bundled");
        std::fs::write(&bundled, "x").unwrap();
        let missing = dir.path().join("missing");
        assert_eq!(
            resolve_singbox_bin(Some(missing.clone()), Some(bundled.clone())).unwrap(),
            bundled
        );
        assert!(matches!(
            resolve_singbox_bin(Some(missing), None),
            Err(BinResolveError::NotFound)
        ));
    }

    #[test]
    fn kernel_info_from_bundled_binary() {
        let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/sing-box/sing-box");
        if !bin.exists() {
            eprintln!("skipped: bundled sing-box not present");
            return;
        }
        let info = kernel_info(&bin, "bundled").unwrap();
        assert_eq!(info.version, "1.13.18");
        assert!(
            info.arch.contains("darwin/arm64") || info.arch.contains("linux/amd64"),
            "arch={}",
            info.arch
        );
        assert_eq!(info.source, "bundled");
    }
}
