use crate::config::model::{Server, ServerType};
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use percent_encoding::{percent_decode_str, percent_encode, NON_ALPHANUMERIC};
use thiserror::Error;
use url::Url;

#[derive(Debug, Error)]
pub enum ShareLinkError {
    #[error("unsupported scheme: {0}")]
    UnsupportedScheme(String),
    #[error("missing field: {0}")]
    MissingField(&'static str),
    #[error("invalid base64 payload")]
    InvalidBase64,
    #[error("invalid url: {0}")]
    InvalidUrl(String),
}

pub fn parse_share_link(input: &str) -> Result<Server, ShareLinkError> {
    let input = input.trim();
    let mut server = if let Some(rest) = input.strip_prefix("ss://") {
        parse_ss(rest)
    } else if let Some(rest) = input.strip_prefix("trojan://") {
        parse_trojan(rest)
    } else if let Some(rest) = input.strip_prefix("vless://") {
        parse_vless(rest)
    } else if let Some(rest) = input.strip_prefix("vmess://") {
        parse_vmess(rest)
    } else if let Some(rest) = input
        .strip_prefix("hysteria2://")
        .or_else(|| input.strip_prefix("hy2://"))
    {
        parse_hysteria2(rest)
    } else {
        let scheme = input.split(':').next().unwrap_or("");
        Err(ShareLinkError::UnsupportedScheme(
            scheme.chars().take(16).collect(),
        ))
    }?;
    if server.type_ != ServerType::Vmess {
        server.name = percent_decode_str(&server.name)
            .decode_utf8_lossy()
            .into_owned();
    }
    server.host = server.host.trim_matches(['[', ']']).to_string();
    if server.name.trim().is_empty() {
        server.name = server.host.clone();
    }
    Ok(server)
}

fn parse_vless(rest: &str) -> Result<Server, ShareLinkError> {
    let url = Url::parse(&format!("vless://{rest}"))
        .map_err(|e| ShareLinkError::InvalidUrl(e.to_string()))?;
    let uuid = url.username().to_string();
    if uuid.is_empty() {
        return Err(ShareLinkError::MissingField("uuid"));
    }
    let host = url
        .host_str()
        .ok_or(ShareLinkError::MissingField("host"))?
        .to_string();
    let port = url.port().unwrap_or(443);
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    let security = get("security");
    let insecure =
        get("allowInsecure").as_deref() == Some("1") || get("insecure").as_deref() == Some("1");
    Ok(Server {
        id: String::new(),
        type_: ServerType::Vless,
        name: url.fragment().unwrap_or("").to_string(),
        host: host.clone(),
        port,
        password: String::new(),
        cipher: None,
        sni: get("sni").or(if security.as_deref() == Some("tls") {
            Some(host.clone())
        } else {
            None
        }),
        udp: true,
        insecure,
        uuid: Some(uuid),
        alter_id: None,
        security,
        network: get("type"),
        ws_path: get("path"),
        ws_host: get("host"),
        grpc_service_name: get("serviceName"),
        flow: get("flow"),
        reality_public_key: get("pbk"),
        reality_short_id: get("sid"),
        obfs: None,
        obfs_password: None,
        fingerprint: get("fp"),
        alpn: get("alpn")
            .map(|a| a.split(',').map(String::from).collect())
            .unwrap_or_default(),
    })
}

fn parse_vmess(rest: &str) -> Result<Server, ShareLinkError> {
    let decoded = decode_userinfo(rest)?;
    let v: serde_json::Value = serde_json::from_str(&decoded)
        .map_err(|_| ShareLinkError::InvalidUrl("vmess json".into()))?;
    let host = v["add"].as_str().unwrap_or("").to_string();
    if host.is_empty() {
        return Err(ShareLinkError::MissingField("host"));
    }
    let number = |key: &str| {
        v[key]
            .as_str()
            .and_then(|s| s.parse::<u16>().ok())
            .or_else(|| v[key].as_u64().and_then(|n| u16::try_from(n).ok()))
    };
    let port = number("port")
        .filter(|n| *n != 0)
        .ok_or(ShareLinkError::MissingField("port"))?;
    let tls = v["tls"].as_str().unwrap_or("");
    let ws_host = v["host"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(String::from);
    let sni = (tls == "tls").then(|| {
        v["sni"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or(ws_host.as_deref())
            .unwrap_or(&host)
            .to_owned()
    });
    Ok(Server {
        id: String::new(),
        type_: ServerType::Vmess,
        name: v["ps"].as_str().unwrap_or("").to_string(),
        host,
        port,
        password: String::new(),
        cipher: None,
        sni,
        udp: true,
        insecure: v["allowInsecure"].as_str() == Some("1")
            || v["allowInsecure"].as_bool() == Some(true),
        uuid: Some(v["id"].as_str().unwrap_or("").to_string()),
        alter_id: number("aid"),
        security: Some(v["scy"].as_str().unwrap_or("auto").to_string()),
        network: Some(v["net"].as_str().unwrap_or("tcp").to_string()),
        ws_path: Some(v["path"].as_str().unwrap_or("").to_string()),
        ws_host,
        grpc_service_name: v["path"].as_str().map(String::from),
        flow: None,
        reality_public_key: None,
        reality_short_id: None,
        obfs: None,
        obfs_password: None,
        ..Default::default()
    })
}

fn parse_hysteria2(rest: &str) -> Result<Server, ShareLinkError> {
    let url = Url::parse(&format!("hysteria2://{rest}"))
        .map_err(|e| ShareLinkError::InvalidUrl(e.to_string()))?;
    let password = percent_decode_str(url.username())
        .decode_utf8_lossy()
        .into_owned();
    let host = url
        .host_str()
        .ok_or(ShareLinkError::MissingField("host"))?
        .to_string();
    let port = url.port().unwrap_or(443);
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    let insecure =
        get("insecure").as_deref() == Some("1") || get("allowInsecure").as_deref() == Some("1");
    Ok(Server {
        id: String::new(),
        type_: ServerType::Hysteria2,
        name: url.fragment().unwrap_or("").to_string(),
        host,
        port,
        password,
        cipher: None,
        sni: get("sni"),
        udp: true,
        insecure,
        obfs: get("obfs"),
        obfs_password: get("obfs-password"),
        ..Default::default()
    })
}

fn decode_userinfo(userinfo: &str) -> Result<String, ShareLinkError> {
    URL_SAFE_NO_PAD
        .decode(userinfo)
        .or_else(|_| STANDARD.decode(userinfo))
        .or_else(|_| STANDARD_NO_PAD.decode(userinfo))
        .or_else(|_| URL_SAFE.decode(userinfo))
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|_| ShareLinkError::InvalidBase64)
}

fn build_ss(decoded: &str, hostport: &str, fragment: &str) -> Result<Server, ShareLinkError> {
    let (method, password) = decoded
        .split_once(':')
        .ok_or(ShareLinkError::MissingField("method:password"))?;
    let (host, port) = hostport
        .rsplit_once(':')
        .ok_or(ShareLinkError::MissingField("port"))?;
    Ok(Server {
        id: String::new(),
        type_: ServerType::Shadowsocks,
        name: fragment.to_string(),
        host: host.to_string(),
        port: port
            .parse()
            .map_err(|_| ShareLinkError::MissingField("port"))?,
        password: password.to_string(),
        cipher: Some(method.to_string()),
        sni: None,
        udp: true,
        insecure: false,
        ..Default::default()
    })
}

fn finish_ss(userinfo: &str, hostport: &str, fragment: &str) -> Result<Server, ShareLinkError> {
    let info = percent_decode_str(userinfo).decode_utf8_lossy();
    let decoded = if info.contains(':') {
        info.into_owned()
    } else {
        decode_userinfo(&info)?
    };
    build_ss(&decoded, hostport.trim_end_matches('/'), fragment)
}

fn parse_ss(rest: &str) -> Result<Server, ShareLinkError> {
    let (body, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let (body, options) = body.split_once('?').unwrap_or((body, ""));
    if options.contains("plugin=") {
        return Err(ShareLinkError::UnsupportedScheme("ss plugin".into()));
    }
    match body.rsplit_once('@') {
        Some((userinfo, rest2)) => {
            let hostport = rest2;
            finish_ss(userinfo, hostport, fragment)
        }
        None => {
            // legacy: 整个 payload 是 base64("method:password@host:port")
            let decoded = decode_userinfo(body)?;
            let (userinfo, hostport) = decoded
                .rsplit_once('@')
                .ok_or(ShareLinkError::MissingField("userinfo"))?;
            build_ss(userinfo, hostport, fragment)
        }
    }
}

fn parse_trojan(rest: &str) -> Result<Server, ShareLinkError> {
    let url = Url::parse(&format!("trojan://{rest}"))
        .map_err(|e| ShareLinkError::InvalidUrl(e.to_string()))?;
    // `trojan://pass@host` 把整段 userinfo 当作 username；显式 `user:pass` 时
    // password() 返回密码。两者都是百分号编码，需要解码。
    let raw_password = url.password().unwrap_or(url.username());
    let password = percent_decode_str(raw_password)
        .decode_utf8_lossy()
        .into_owned();
    let host = url
        .host_str()
        .ok_or(ShareLinkError::MissingField("host"))?
        .to_string();
    let port = url.port().unwrap_or(443);
    let sni = url
        .query_pairs()
        .find(|(k, _)| k == "sni")
        .map(|(_, v)| v.into_owned());
    let name = url.fragment().unwrap_or("").to_string();
    let sni = Some(sni.unwrap_or_else(|| host.clone()));
    let opt = |key: &str| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    Ok(Server {
        id: String::new(),
        type_: ServerType::Trojan,
        name,
        host,
        port,
        password,
        cipher: None,
        sni,
        udp: true,
        network: opt("type"),
        ws_path: opt("path"),
        ws_host: opt("host"),
        grpc_service_name: opt("serviceName"),
        fingerprint: opt("fp"),
        insecure: url
            .query_pairs()
            .any(|(k, v)| (k == "allowInsecure" || k == "insecure") && v == "1"),
        ..Default::default()
    })
}

pub fn generate_share_link(s: &Server) -> Result<String, ShareLinkError> {
    let host = if s.host.contains(':') && !s.host.starts_with('[') {
        format!("[{}]", s.host)
    } else {
        s.host.clone()
    };
    match s.type_ {
        ServerType::Shadowsocks => {
            let cipher = s
                .cipher
                .as_deref()
                .ok_or(ShareLinkError::MissingField("cipher"))?;
            let userinfo = URL_SAFE_NO_PAD.encode(format!("{cipher}:{}", s.password));
            Ok(format!(
                "ss://{userinfo}@{}:{}#{}",
                host,
                s.port,
                percent_encode(s.name.as_bytes(), NON_ALPHANUMERIC)
            ))
        }
        ServerType::Trojan => {
            let encoded = percent_encode(s.password.as_bytes(), NON_ALPHANUMERIC).to_string();
            let mut url = Url::parse(&format!("trojan://{encoded}@{}:{}", host, s.port))
                .map_err(|e| ShareLinkError::InvalidUrl(e.to_string()))?;
            url.set_fragment(Some(&s.name));
            for (key, value) in [
                ("type", &s.network),
                ("path", &s.ws_path),
                ("host", &s.ws_host),
                ("serviceName", &s.grpc_service_name),
                ("fp", &s.fingerprint),
            ] {
                if let Some(v) = value {
                    url.query_pairs_mut().append_pair(key, v);
                }
            }
            if let Some(sni) = &s.sni {
                url.query_pairs_mut().append_pair("sni", sni);
            }
            if s.insecure {
                url.query_pairs_mut().append_pair("allowInsecure", "1");
            }
            Ok(url.to_string())
        }
        ServerType::Vless => {
            let mut url = Url::parse(&format!(
                "vless://{}@{}:{}",
                s.uuid.clone().unwrap_or_default(),
                host,
                s.port
            ))
            .map_err(|e| ShareLinkError::InvalidUrl(e.to_string()))?;
            url.set_fragment(Some(&s.name));
            if let Some(n) = &s.grpc_service_name {
                url.query_pairs_mut().append_pair("serviceName", n);
            }
            if let Some(n) = &s.fingerprint {
                url.query_pairs_mut().append_pair("fp", n);
            }
            if let Some(n) = &s.network {
                url.query_pairs_mut().append_pair("type", n);
            }
            if let Some(p) = &s.ws_path {
                url.query_pairs_mut().append_pair("path", p);
            }
            if let Some(h) = &s.ws_host {
                url.query_pairs_mut().append_pair("host", h);
            }
            if let Some(sni) = &s.sni {
                url.query_pairs_mut().append_pair("sni", sni);
            }
            if let Some(sec) = &s.security {
                url.query_pairs_mut().append_pair("security", sec);
            }
            if let Some(f) = &s.flow {
                url.query_pairs_mut().append_pair("flow", f);
            }
            if let Some(p) = &s.reality_public_key {
                url.query_pairs_mut().append_pair("pbk", p);
            }
            if let Some(sid) = &s.reality_short_id {
                url.query_pairs_mut().append_pair("sid", sid);
            }
            if s.insecure {
                url.query_pairs_mut().append_pair("allowInsecure", "1");
            }
            Ok(url.to_string())
        }
        ServerType::Vmess => {
            let v = serde_json::json!({
                "v": "2",
                "ps": s.name,
                "add": s.host,
                "port": s.port.to_string(),
                "id": s.uuid.clone().unwrap_or_default(),
                "aid": s.alter_id.unwrap_or(0).to_string(),
                "scy": s.security.clone().unwrap_or_else(|| "auto".into()),
                "net": s.network.clone().unwrap_or_else(|| "tcp".into()),
                "path": s.ws_path.as_ref().or(s.grpc_service_name.as_ref()).cloned().unwrap_or_default(),
                "sni": s.sni.clone().unwrap_or_default(),
                "host": s.ws_host.clone().unwrap_or_default(),
                "tls": if s.sni.is_some() { "tls" } else { "" },
                "allowInsecure": s.insecure
            });
            Ok(format!("vmess://{}", URL_SAFE_NO_PAD.encode(v.to_string())))
        }
        ServerType::Hysteria2 => {
            let mut url = Url::parse(&format!(
                "hysteria2://{}@{}:{}",
                percent_encode(s.password.as_bytes(), NON_ALPHANUMERIC),
                host,
                s.port
            ))
            .map_err(|e| ShareLinkError::InvalidUrl(e.to_string()))?;
            url.set_fragment(Some(&s.name));
            for (key, value) in [
                ("type", &s.network),
                ("path", &s.ws_path),
                ("host", &s.ws_host),
                ("serviceName", &s.grpc_service_name),
                ("fp", &s.fingerprint),
            ] {
                if let Some(v) = value {
                    url.query_pairs_mut().append_pair(key, v);
                }
            }
            if let Some(sni) = &s.sni {
                url.query_pairs_mut().append_pair("sni", sni);
            }
            if let Some(o) = &s.obfs {
                url.query_pairs_mut().append_pair("obfs", o);
            }
            if let Some(op) = &s.obfs_password {
                url.query_pairs_mut().append_pair("obfs-password", op);
            }
            if s.insecure {
                url.query_pairs_mut().append_pair("insecure", "1");
            }
            Ok(url.to_string())
        }
        ServerType::Tuic | ServerType::WireGuard => Err(ShareLinkError::UnsupportedScheme(
            format!("{:?}", s.type_).to_lowercase(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::ServerType;

    #[test]
    fn parse_ss_sip002() {
        let s = parse_share_link("ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#node").unwrap();
        assert_eq!(s.type_, ServerType::Shadowsocks);
        assert_eq!(s.host, "1.2.3.4");
        assert_eq!(s.port, 8388);
        assert_eq!(s.cipher.as_deref(), Some("aes-256-gcm"));
        assert_eq!(s.password, "pwd");
        assert_eq!(s.name, "node");
    }

    #[test]
    fn parse_ss_legacy() {
        // base64("aes-256-gcm:pwd@1.2.3.4:8388")
        let s = parse_share_link("ss://YWVzLTI1Ni1nY206cHdkQDEuMi4zLjQ6ODM4OA==").unwrap();
        assert_eq!(s.cipher.as_deref(), Some("aes-256-gcm"));
        assert_eq!(s.host, "1.2.3.4");
    }

    #[test]
    fn parse_trojan_with_sni() {
        let s = parse_share_link("trojan://pass%40word@example.com:443?sni=cdn.example.com#my")
            .unwrap();
        assert_eq!(s.type_, ServerType::Trojan);
        assert_eq!(s.host, "example.com");
        assert_eq!(s.password, "pass@word");
        assert_eq!(s.sni.as_deref(), Some("cdn.example.com"));
        assert_eq!(s.name, "my");
    }

    #[test]
    fn roundtrip_ss() {
        let s = parse_share_link("ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#node").unwrap();
        let link = generate_share_link(&s).unwrap();
        let s2 = parse_share_link(&link).unwrap();
        assert_eq!(s.cipher, s2.cipher);
        assert_eq!(s.host, s2.host);
        assert_eq!(s.port, s2.port);
        assert_eq!(s.password, s2.password);
    }

    #[test]
    fn parse_vless_and_roundtrip() {
        let s = parse_share_link(
            "vless://12345678-1234-1234-1234-1234567890ab@1.2.3.4:443?type=ws&path=%2F&host=cdn.example.com&security=tls&sni=cdn.example.com&flow=xtls-rprx-vision#vless-node",
        )
        .unwrap();
        assert_eq!(s.type_, ServerType::Vless);
        assert_eq!(
            s.uuid.as_deref(),
            Some("12345678-1234-1234-1234-1234567890ab")
        );
        assert_eq!(s.network.as_deref(), Some("ws"));
        assert_eq!(s.sni.as_deref(), Some("cdn.example.com"));
        let link = generate_share_link(&s).unwrap();
        let s2 = parse_share_link(&link).unwrap();
        assert_eq!(s2.uuid, s.uuid);
        assert_eq!(s2.host, s.host);
    }

    #[test]
    fn parse_vmess() {
        let json = r#"{"v":"2","ps":"vm","add":"1.2.3.4","port":"443","id":"12345678-1234-1234-1234-1234567890ab","aid":"0","scy":"auto","net":"ws","path":"/x","host":"cdn.example.com","tls":"tls"}"#;
        let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(json);
        let s = parse_share_link(&format!("vmess://{b64}")).unwrap();
        assert_eq!(s.type_, ServerType::Vmess);
        assert_eq!(s.host, "1.2.3.4");
        assert_eq!(s.sni.as_deref(), Some("cdn.example.com"));
        let link = generate_share_link(&s).unwrap();
        let s2 = parse_share_link(&link).unwrap();
        assert_eq!(s2.uuid, s.uuid);
    }

    #[test]
    fn parse_hysteria2_and_roundtrip() {
        let s = parse_share_link(
            "hysteria2://pass@1.2.3.4:443?sni=cdn.example.com&obfs=salamander&obfs-password=opw&insecure=1#hy",
        )
        .unwrap();
        assert_eq!(s.type_, ServerType::Hysteria2);
        assert_eq!(s.password, "pass");
        assert_eq!(s.obfs.as_deref(), Some("salamander"));
        assert!(s.insecure);
        let link = generate_share_link(&s).unwrap();
        let s2 = parse_share_link(&link).unwrap();
        assert_eq!(s2.password, s.password);
        assert_eq!(s2.sni, s.sni);
    }

    #[test]
    fn errors() {
        assert!(matches!(
            parse_share_link("tuic://x@y:1"),
            Err(ShareLinkError::UnsupportedScheme(_))
        ));
        assert!(matches!(
            parse_share_link("ss://not-base64@1.2.3.4:1"),
            Err(ShareLinkError::InvalidBase64)
        ));
    }
}
