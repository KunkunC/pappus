use crate::config::model::{AppConfig, Server, ServerType};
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
    let server = crate::server::selected_server(cfg).ok_or(BackendError::NoServerSelected)?;
    let tag = format!("server-{}", server.id);
    let clash_port = crate::traffic::clash_api_port(cfg.proxy.mixed_port, cfg.proxy.pac_port);
    let mut outbound = match server.type_ {
        ServerType::Trojan => json!({
            "type": "trojan",
            "tag": tag,
            "server": server.host,
            "server_port": server.port,
            "password": server.password,
            "tls": tls_json(server)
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
        ServerType::Vless => {
            let uuid = server
                .uuid
                .clone()
                .ok_or_else(|| BackendError::Invalid("uuid required for vless".into()))?;
            let mut o = json!({
                "type": "vless", "tag": tag, "server": server.host,
                "server_port": server.port, "uuid": uuid
            });
            if let Some(flow) = &server.flow {
                o["flow"] = json!(flow);
            }
            if let Some(tls) = tls_json(server) {
                o["tls"] = tls;
            }
            o
        }
        ServerType::Vmess => {
            let uuid = server
                .uuid
                .clone()
                .ok_or_else(|| BackendError::Invalid("uuid required for vmess".into()))?;
            let mut o = json!({
                "type": "vmess", "tag": tag, "server": server.host,
                "server_port": server.port, "uuid": uuid,
                "security": server.security.as_deref().filter(|s| !matches!(*s, "tls" | "reality" | "")).unwrap_or("auto"),
                "alter_id": server.alter_id.unwrap_or(0)
            });
            if let Some(tls) = tls_json(server) {
                o["tls"] = tls;
            }
            o
        }
        ServerType::Hysteria2 => {
            let mut o = json!({
                "type": "hysteria2", "tag": tag, "server": server.host,
                "server_port": server.port, "password": server.password
            });
            if let Some(tls) = tls_json(server) {
                o["tls"] = tls;
            }
            if server.obfs.as_deref() == Some("salamander") {
                o["obfs"] = json!({
                    "type": "salamander",
                    "password": server.obfs_password.clone().unwrap_or_default()
                });
            }
            o
        }
        ServerType::Tuic | ServerType::WireGuard => {
            return Err(BackendError::Invalid(
                "tuic/wireguard not implemented yet".into(),
            ));
        }
    };
    if let Some(t) = transport_json(server) {
        outbound["transport"] = t;
    }
    if !cfg.proxy.udp || !server.udp {
        outbound["network"] = json!("tcp");
    }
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
        "experimental": {
            "clash_api": {
                "external_controller": format!("127.0.0.1:{clash_port}"),
                "external_ui": "",
                "secret": ""
            }
        }
    }))
}

fn tls_json(server: &Server) -> Option<Value> {
    let reality = server.security.as_deref() == Some("reality");
    let enabled = matches!(server.security.as_deref(), Some("tls") | Some("reality"))
        || server.sni.is_some()
        || matches!(server.type_, ServerType::Hysteria2 | ServerType::Trojan);
    if !enabled {
        return None;
    }
    let mut tls = json!({
        "enabled": true,
        "server_name": server.sni.clone().unwrap_or_else(|| server.host.clone()),
        "insecure": server.insecure
    });
    if !server.alpn.is_empty() {
        tls["alpn"] = json!(server.alpn);
    }
    if (reality || server.fingerprint.is_some()) && server.type_ != ServerType::Hysteria2 {
        tls["utls"] = json!({ "enabled": true, "fingerprint": server.fingerprint.as_deref().unwrap_or("chrome") });
    }
    if reality {
        tls["reality"] = json!({
            "enabled": true,
            "public_key": server.reality_public_key.clone().unwrap_or_default(),
            "short_id": server.reality_short_id.clone().unwrap_or_default()
        });
    }
    Some(tls)
}

fn transport_json(server: &Server) -> Option<Value> {
    match server.network.as_deref() {
        Some("ws") => Some(json!({
            "type": "ws",
            "path": server.ws_path.clone().unwrap_or_default(),
            "headers": { "Host": server.ws_host.as_deref().or(server.sni.as_deref()).unwrap_or(&server.host) }
        })),
        Some("grpc") => Some(json!({
            "type": "grpc",
            "service_name": server.grpc_service_name.clone().unwrap_or_default()
        })),
        Some("http") => Some(json!({
            "type": "http",
            "host": [server.ws_host.as_deref().or(server.sni.as_deref()).unwrap_or(&server.host)],
            "path": server.ws_path.clone().unwrap_or_default()
        })),
        _ => None,
    }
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
            insecure: false,
            ..Default::default()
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
        // 不再配置远程 DNS，避免解析服务器域名时自引用死循环
        assert!(v.get("dns").is_none());
        // clash_api 用于流量统计
        assert_eq!(
            v["experimental"]["clash_api"]["external_controller"],
            "127.0.0.1:1081"
        );
    }

    #[test]
    fn no_selected_server_errors() {
        assert!(matches!(
            build_singbox_config(&AppConfig::default()),
            Err(BackendError::NoServerSelected)
        ));
    }

    #[test]
    fn vless_config_with_reality() {
        let mut s = trojan();
        s.type_ = ServerType::Vless;
        s.uuid = Some("12345678-1234-1234-1234-1234567890ab".into());
        s.security = Some("reality".into());
        s.reality_public_key = Some("pk".into());
        s.reality_short_id = Some("abcd".into());
        let v = build_singbox_config(&cfg_with(s)).unwrap();
        assert_eq!(v["outbounds"][0]["type"], "vless");
        assert_eq!(v["outbounds"][0]["tls"]["reality"]["enabled"], true);
        assert_eq!(v["outbounds"][0]["tls"]["utls"]["enabled"], true);
    }

    fn sample_servers() -> Vec<Server> {
        let mut tro = trojan();
        tro.id = "tro".into();

        let mut ss = trojan();
        ss.id = "ss".into();
        ss.type_ = ServerType::Shadowsocks;
        ss.cipher = Some("aes-256-gcm".into());

        let mut vless = trojan();
        vless.id = "vl".into();
        vless.type_ = ServerType::Vless;
        vless.uuid = Some("12345678-1234-1234-1234-1234567890ab".into());
        vless.security = Some("tls".into());
        vless.network = Some("ws".into());
        vless.ws_path = Some("/ws".into());
        vless.ws_host = Some("cdn.example.com".into());

        let mut vless_reality = vless.clone();
        vless_reality.id = "vr".into();
        vless_reality.security = Some("reality".into());
        vless_reality.network = Some("tcp".into());
        vless_reality.flow = Some("xtls-rprx-vision".into());
        vless_reality.reality_public_key =
            Some("mBPW6Nw0MxW3ysJ1nu-COQxgvNfis_KS9FnnBbN-lW0".into());
        vless_reality.reality_short_id = Some("abcd".into());

        let mut vmess = trojan();
        vmess.id = "vm".into();
        vmess.type_ = ServerType::Vmess;
        vmess.uuid = Some("12345678-1234-1234-1234-1234567890ab".into());
        vmess.alter_id = Some(0);
        vmess.security = Some("auto".into());
        vmess.network = Some("grpc".into());
        vmess.grpc_service_name = Some("svc".into());

        let mut hy2 = trojan();
        hy2.id = "hy".into();
        hy2.type_ = ServerType::Hysteria2;
        hy2.obfs = Some("salamander".into());
        hy2.obfs_password = Some("opw".into());

        vec![tro, ss, vless, vless_reality, vmess, hy2]
    }

    #[test]
    fn all_protocol_configs_pass_kernel_schema_check() {
        let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../resources/sing-box/sing-box");
        if !bin.exists() {
            eprintln!("skipped: bundled sing-box not present");
            return;
        }
        for s in sample_servers() {
            let cfg = build_singbox_config(&cfg_with(s.clone())).unwrap();
            let dir = tempfile::tempdir().unwrap();
            let cfg_path = dir.path().join("config.json");
            std::fs::write(&cfg_path, serde_json::to_vec(&cfg).unwrap()).unwrap();
            let out = std::process::Command::new(&bin)
                .arg("check")
                .arg("-c")
                .arg(&cfg_path)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "sing-box check failed for {}: {}\nconfig={}",
                format!("{:?}", s.type_),
                String::from_utf8_lossy(&out.stderr),
                serde_json::to_string_pretty(&cfg).unwrap()
            );
        }
    }

    #[test]
    fn hysteria2_config() {
        let mut s = trojan();
        s.type_ = ServerType::Hysteria2;
        s.password = "pw".into();
        s.sni = Some("cdn.example.com".into());
        s.obfs = Some("salamander".into());
        s.obfs_password = Some("opw".into());
        let v = build_singbox_config(&cfg_with(s)).unwrap();
        assert_eq!(v["outbounds"][0]["type"], "hysteria2");
        assert_eq!(v["outbounds"][0]["obfs"]["type"], "salamander");
    }
}
