use crate::backend::binary::kernel_info;
use crate::backend::manager::CoreManager;
use crate::config::model::AppConfig;
use crate::runtime::endpoints_from_cfg;
use crate::server::test_latency;
use crate::system_proxy::{SystemProxy, SystemProxyError};
use crate::traffic::{clash_api_port, fetch_traffic};
use serde::Serialize;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnoseReport {
    pub schema: String,
    pub ts: String,
    pub config: ConfigSummary,
    pub kernel: KernelSummary,
    pub system_proxy: SystemProxySummary,
    pub server: Option<ServerSummary>,
    pub recent_errors: Vec<ErrorEntry>,
    pub traffic: TrafficSummary,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigSummary {
    pub mode: String,
    pub mixed_port: u16,
    pub pac_port: u16,
    pub selected_server: Option<String>,
    pub servers_count: usize,
    pub subscriptions_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KernelSummary {
    pub running: bool,
    pub last_exit: Option<i32>,
    pub version: Option<String>,
    pub arch: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemProxySummary {
    pub consistent: Option<bool>,
    pub detail: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSummary {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub latency_ms: Option<u128>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorEntry {
    pub ts: String,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSummary {
    pub up: u64,
    pub down: u64,
}

fn now_rfc3339() -> String {
    use time::format_description::well_known::Rfc3339;
    time::OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_default()
}

/// 聚合诊断报告：配置 / 内核 / 系统代理一致性 / 服务器延迟 / 最近错误 / 流量。
pub async fn build_report(
    cfg: &AppConfig,
    manager: Option<&CoreManager>,
    bin: Option<&Path>,
    proxy: &dyn SystemProxy,
    log_path: &Path,
) -> DiagnoseReport {
    let kernel = if let Some(m) = manager {
        let (version, arch) = bin
            .and_then(|b| kernel_info(b, "bundled").ok())
            .map(|k| (Some(k.version), Some(k.arch)))
            .unwrap_or((None, None));
        KernelSummary {
            running: m.is_running(),
            last_exit: m.last_exit(),
            version,
            arch,
        }
    } else {
        KernelSummary {
            running: false,
            last_exit: None,
            version: None,
            arch: None,
        }
    };

    let system_proxy = match endpoints_from_cfg(cfg) {
        Ok(endpoints) => match proxy.matches(&cfg.mode, &endpoints) {
            Ok(consistent) => SystemProxySummary {
                consistent: Some(consistent),
                detail: None,
            },
            Err(e) => SystemProxySummary {
                consistent: None,
                detail: Some(e.to_string()),
            },
        },
        Err(e) => SystemProxySummary {
            consistent: None,
            detail: Some(e.to_string()),
        },
    };

    let server = cfg
        .servers
        .iter()
        .find(|s| Some(&s.id) == cfg.selected_server.as_ref())
        .map(|s| ServerSummary {
            name: s.name.clone(),
            host: s.host.clone(),
            port: s.port,
            latency_ms: None,
        });

    let traffic = fetch_traffic(clash_api_port(cfg.proxy.mixed_port, cfg.proxy.pac_port))
        .await
        .unwrap_or_default();

    DiagnoseReport {
        schema: "diagnose.v1".into(),
        ts: now_rfc3339(),
        config: ConfigSummary {
            mode: serde_json::to_value(cfg.mode)
                .ok()
                .and_then(|v| v.as_str().map(|s| s.to_string()))
                .unwrap_or_default(),
            mixed_port: cfg.proxy.mixed_port,
            pac_port: cfg.proxy.pac_port,
            selected_server: cfg.selected_server.clone(),
            servers_count: cfg.servers.len(),
            subscriptions_count: cfg.subscriptions.len(),
        },
        kernel,
        system_proxy,
        server,
        recent_errors: collect_recent_errors(log_path, 10),
        traffic: TrafficSummary {
            up: traffic.up,
            down: traffic.down,
        },
    }
}

/// 从日志文件收集最近 N 条 ERROR/FATAL（已清理 ANSI）。
pub fn collect_recent_errors(path: &Path, limit: usize) -> Vec<ErrorEntry> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in raw.lines().rev() {
        let clean = crate::backend::manager::sanitize_log_line(line);
        if clean.contains("ERROR") || clean.contains("FATAL") {
            let mut parts = clean.splitn(2, ' ');
            let first = parts.next().unwrap_or("").to_string();
            let ts = if first.contains('T') {
                first
            } else {
                String::new()
            };
            out.push(ErrorEntry {
                ts,
                level: if clean.contains("FATAL") {
                    "FATAL".into()
                } else {
                    "ERROR".into()
                },
                message: parts.next().unwrap_or(&clean).to_string(),
            });
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

/// 测服务器 TCP 延迟并填充报告（供需要真实延迟的调用方使用）。
pub async fn fill_server_latency(report: &mut DiagnoseReport, timeout: Duration) {
    if let Some(server) = &mut report.server {
        server.latency_ms = match test_latency(&server.host, server.port, timeout).await {
            Ok(d) => Some(d.as_millis()),
            Err(_) => None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_serializes_with_schema() {
        let cfg = AppConfig::default();
        let report = DiagnoseReport {
            schema: "diagnose.v1".into(),
            ts: "2026-08-13T00:00:00Z".into(),
            config: ConfigSummary {
                mode: "pac".into(),
                mixed_port: cfg.proxy.mixed_port,
                pac_port: cfg.proxy.pac_port,
                selected_server: None,
                servers_count: 0,
                subscriptions_count: 0,
            },
            kernel: KernelSummary {
                running: false,
                last_exit: None,
                version: None,
                arch: None,
            },
            system_proxy: SystemProxySummary {
                consistent: Some(false),
                detail: None,
            },
            server: None,
            recent_errors: Vec::new(),
            traffic: TrafficSummary { up: 0, down: 0 },
        };
        let v: serde_json::Value = serde_json::to_value(&report).unwrap();
        assert_eq!(v["schema"], "diagnose.v1");
        assert_eq!(v["config"]["mode"], "pac");
    }

    #[test]
    fn collect_errors_from_log_text() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pappus.log");
        std::fs::write(
            &path,
            "2026-08-13T00:00:01Z INFO ok\n\
             2026-08-13T00:00:02Z ERROR boom\n\
             2026-08-13T00:00:03Z FATAL fatal\n",
        )
        .unwrap();
        let errors = collect_recent_errors(&path, 10);
        assert_eq!(errors.len(), 2);
        assert_eq!(errors[0].level, "FATAL");
        assert!(errors[1].message.contains("boom"));
    }
}
