use crate::config::model::{Server, ServerType};
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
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
    if let Some(rest) = input.strip_prefix("ss://") {
        parse_ss(rest)
    } else if let Some(rest) = input.strip_prefix("trojan://") {
        parse_trojan(rest)
    } else {
        let scheme = input.split(':').next().unwrap_or("");
        Err(ShareLinkError::UnsupportedScheme(scheme.to_string()))
    }
}

fn decode_userinfo(userinfo: &str) -> Result<String, ShareLinkError> {
    URL_SAFE_NO_PAD
        .decode(userinfo)
        .or_else(|_| STANDARD.decode(userinfo))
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
    })
}

fn finish_ss(userinfo: &str, hostport: &str, fragment: &str) -> Result<Server, ShareLinkError> {
    let decoded = decode_userinfo(userinfo)?;
    build_ss(&decoded, hostport, fragment)
}

fn parse_ss(rest: &str) -> Result<Server, ShareLinkError> {
    match rest.split_once('@') {
        Some((userinfo, rest2)) => {
            let (hostport, fragment) = rest2.split_once('#').unwrap_or((rest2, ""));
            finish_ss(userinfo, hostport, fragment)
        }
        None => {
            // legacy: 整个 payload 是 base64("method:password@host:port")
            let decoded = decode_userinfo(rest)?;
            let (userinfo, hostport) = decoded
                .split_once('@')
                .ok_or(ShareLinkError::MissingField("userinfo"))?;
            build_ss(userinfo, hostport, "")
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
        insecure: url
            .query_pairs()
            .any(|(k, v)| (k == "allowInsecure" || k == "insecure") && v == "1"),
    })
}

pub fn generate_share_link(s: &Server) -> Result<String, ShareLinkError> {
    match s.type_ {
        ServerType::Shadowsocks => {
            let cipher = s
                .cipher
                .as_deref()
                .ok_or(ShareLinkError::MissingField("cipher"))?;
            let userinfo = URL_SAFE_NO_PAD.encode(format!("{cipher}:{}", s.password));
            Ok(format!("ss://{userinfo}@{}:{}#{}", s.host, s.port, s.name))
        }
        ServerType::Trojan => {
            let encoded = percent_encode(s.password.as_bytes(), NON_ALPHANUMERIC).to_string();
            let mut url = Url::parse(&format!("trojan://{encoded}@{}:{}", s.host, s.port))
                .map_err(|e| ShareLinkError::InvalidUrl(e.to_string()))?;
            url.set_fragment(Some(&s.name));
            if let Some(sni) = &s.sni {
                url.query_pairs_mut().append_pair("sni", sni);
            }
            if s.insecure {
                url.query_pairs_mut().append_pair("allowInsecure", "1");
            }
            Ok(url.to_string())
        }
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
    fn errors() {
        assert!(matches!(
            parse_share_link("vless://x@y:1"),
            Err(ShareLinkError::UnsupportedScheme(_))
        ));
        assert!(matches!(
            parse_share_link("ss://not-base64@1.2.3.4:1"),
            Err(ShareLinkError::InvalidBase64)
        ));
    }
}
