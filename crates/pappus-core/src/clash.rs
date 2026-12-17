//! Import only the proxy list. A remote profile never controls our listeners,
//! rule providers, system proxy settings or runtime paths.
use crate::config::model::{Server, ServerType};
use serde::Deserialize;
use serde_yaml_ng::Value;

#[derive(Deserialize)]
pub(crate) struct Profile {
    pub proxies: Vec<Value>,
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Sequence(items) => items.first().and_then(text),
        _ => None,
    }
}

fn flag(v: &Value) -> Option<bool> {
    v.as_bool()
        .or_else(|| match text(v)?.to_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        })
}

pub(crate) fn parse(p: &Value) -> Option<Server> {
    let get = |key: &str| text(&p[key]);
    let type_ = match get("type")?.to_lowercase().as_str() {
        "ss" | "shadowsocks" if get("plugin").is_none() => ServerType::Shadowsocks,
        "trojan" => ServerType::Trojan,
        "vless" => ServerType::Vless,
        "vmess" => ServerType::Vmess,
        "hysteria2" | "hy2" => ServerType::Hysteria2,
        _ => return None,
    };
    let host = get("server")?;
    let reality = text(&p["reality-opts"]["public-key"]);
    if !p["reality-opts"].is_null() && reality.is_none() {
        return None;
    }
    let tls = flag(&p["tls"]).unwrap_or(false)
        || reality.is_some()
        || matches!(type_, ServerType::Trojan | ServerType::Hysteria2);
    let sni = tls.then(|| {
        get("servername")
            .or_else(|| get("sni"))
            .unwrap_or_else(|| host.clone())
    });
    let security = match type_ {
        ServerType::Vless if reality.is_some() => Some("reality".into()),
        ServerType::Vless if tls => Some("tls".into()),
        ServerType::Vmess => get("cipher"),
        _ => None,
    };
    let network = get("network").map(|n| n.to_lowercase());
    let opts = match network.as_deref() {
        Some("http") => &p["http-opts"],
        _ => &p["ws-opts"],
    };
    let headers = &opts["headers"];
    let alpn = match &p["alpn"] {
        Value::Sequence(a) => a.iter().filter_map(text).collect(),
        _ => get("alpn").into_iter().collect(),
    };
    Some(Server {
        id: String::new(),
        type_,
        name: get("name").unwrap_or_else(|| host.clone()),
        host,
        port: get("port")?.parse().ok()?,
        password: get("password").unwrap_or_default(),
        cipher: if type_ == ServerType::Shadowsocks {
            get("cipher")
        } else {
            None
        },
        sni,
        udp: flag(&p["udp"]).unwrap_or(true),
        insecure: flag(&p["skip-cert-verify"]).unwrap_or(false),
        uuid: get("uuid"),
        alter_id: get("alterId")
            .or_else(|| get("alter-id"))
            .and_then(|a| a.parse().ok()),
        security,
        network,
        ws_path: text(&opts["path"]).or_else(|| get("ws-path")),
        ws_host: text(&headers["Host"])
            .or_else(|| text(&headers["host"]))
            .or_else(|| text(&p["ws-headers"]["Host"])),
        grpc_service_name: text(&p["grpc-opts"]["grpc-service-name"]),
        flow: get("flow"),
        reality_public_key: reality,
        reality_short_id: text(&p["reality-opts"]["short-id"]),
        obfs: get("obfs"),
        obfs_password: get("obfs-password"),
        alpn,
        fingerprint: get("client-fingerprint"),
    })
}
