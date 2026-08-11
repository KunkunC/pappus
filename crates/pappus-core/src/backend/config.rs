use crate::config::model::{AppConfig, ServerType};
use serde_json::{json, Value};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BackendError {
    #[error("no server selected")]
    NoServerSelected,
    #[error("invalid server: {0}")]
    Invalid(String),
}

pub fn build_singbox_config(cfg: &AppConfig) -> Result<Value, BackendError> {
    let server = cfg
        .servers
        .iter()
        .find(|s| Some(&s.id) == cfg.selected_server.as_ref())
        .ok_or(BackendError::NoServerSelected)?;
    let tag = format!("server-{}", server.id);
    let outbound = match server.type_ {
        ServerType::Trojan => json!({
            "type": "trojan",
            "tag": tag,
            "server": server.host,
            "server_port": server.port,
            "password": server.password,
            "tls": {
                "enabled": true,
                "server_name": server.sni.clone().unwrap_or_else(|| server.host.clone()),
                "alpn": ["h2", "http/1.1"]
            }
        }),
        ServerType::Shadowsocks => json!({
            "type": "shadowsocks",
            "tag": tag,
            "server": server.host,
            "server_port": server.port,
            "method": server
                .cipher
                .clone()
                .ok_or_else(|| BackendError::Invalid("cipher missing".into()))?,
            "password": server.password
        }),
    };
    Ok(json!({
        "log": { "level": cfg.logs.level },
        "inbounds": [{
            "type": "mixed",
            "tag": "mixed-in",
            "listen": cfg.proxy.listen,
            "listen_port": cfg.proxy.mixed_port
        }],
        "outbounds": [outbound],
        "route": { "final": format!("server-{}", server.id) },
        "dns": {
            "servers": [{
                "type": "tls",
                "tag": "remote",
                "server": "8.8.8.8",
                "server_port": 853,
                "detour": format!("server-{}", server.id)
            }]
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::{AppConfig, Server, ServerType};

    fn cfg_with(server: Server) -> AppConfig {
        let mut cfg = AppConfig::default();
        let id = server.id.clone();
        cfg.servers.push(server);
        cfg.selected_server = Some(id);
        cfg
    }

    fn trojan() -> Server {
        Server {
            id: "abc".into(),
            type_: ServerType::Trojan,
            name: "t".into(),
            host: "example.com".into(),
            port: 443,
            password: "pw".into(),
            cipher: None,
            sni: Some("cdn.example.com".into()),
            udp: true,
        }
    }

    #[test]
    fn trojan_outbound() {
        let cfg = cfg_with(trojan());
        let v = build_singbox_config(&cfg).unwrap();
        assert_eq!(v["outbounds"][0]["type"], "trojan");
        assert_eq!(v["outbounds"][0]["tls"]["server_name"], "cdn.example.com");
        assert_eq!(v["inbounds"][0]["listen_port"], 1080);
        assert_eq!(v["route"]["final"], "server-abc");
    }

    #[test]
    fn sni_falls_back_to_host() {
        let mut s = trojan();
        s.sni = None;
        let v = build_singbox_config(&cfg_with(s)).unwrap();
        assert_eq!(v["outbounds"][0]["tls"]["server_name"], "example.com");
    }

    #[test]
    fn ss_outbound() {
        let mut s = trojan();
        s.type_ = ServerType::Shadowsocks;
        s.cipher = Some("aes-256-gcm".into());
        let v = build_singbox_config(&cfg_with(s)).unwrap();
        assert_eq!(v["outbounds"][0]["type"], "shadowsocks");
        assert_eq!(v["outbounds"][0]["method"], "aes-256-gcm");
    }

    #[test]
    fn kernel_v113_schema() {
        let cfg = cfg_with(trojan());
        let v = build_singbox_config(&cfg).unwrap();
        // sing-box 1.12+ mixed inbound 不再接受 udp 字段
        assert!(v["inbounds"][0].get("udp").is_none());
        // DNS 使用新格式（type + server + server_port）
        assert_eq!(v["dns"]["servers"][0]["type"], "tls");
        assert_eq!(v["dns"]["servers"][0]["server"], "8.8.8.8");
        assert_eq!(v["dns"]["servers"][0]["server_port"], 853);
    }

    #[test]
    fn no_selected_server_errors() {
        assert!(matches!(
            build_singbox_config(&AppConfig::default()),
            Err(BackendError::NoServerSelected)
        ));
    }
}
