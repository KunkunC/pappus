use crate::config::model::{Server, ServerType, Subscription, Usage};
use crate::share_link::parse_share_link;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use std::collections::HashMap;
use std::io::Read;
use std::time::Duration;
use thiserror::Error;

const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum SubscriptionError {
    #[error("invalid subscription URL")]
    InvalidUrl,
    #[error("HTTP {0}")]
    Http(u16),
    #[error("subscription download failed")]
    Network,
    #[error("subscription timeout")]
    Timeout,
    #[error("subscription exceeds 8 MiB")]
    TooLarge,
    #[error("no supported nodes")]
    Empty,
}

impl From<reqwest::Error> for SubscriptionError {
    fn from(e: reqwest::Error) -> Self {
        // reqwest's Display includes the full URL and often a private token.
        if e.is_timeout() {
            Self::Timeout
        } else if let Some(status) = e.status() {
            Self::Http(status.as_u16())
        } else {
            Self::Network
        }
    }
}

pub struct Feed {
    pub nodes: Vec<Server>,
    pub skipped: usize,
    pub usage: Option<Usage>,
}

fn usage(value: &str) -> Option<Usage> {
    let items = value
        .split(';')
        .filter_map(|part| {
            let (k, v) = part.split_once('=')?;
            Some((k.trim(), v.trim().parse::<u64>().ok()?))
        })
        .collect::<HashMap<_, _>>();
    if items.is_empty() {
        return None;
    }
    Some(Usage {
        used: items
            .get("upload")
            .copied()
            .unwrap_or(0)
            .saturating_add(items.get("download").copied().unwrap_or(0)),
        total: items.get("total").copied().filter(|n| *n > 0),
        expire: items
            .get("expire")
            .copied()
            .filter(|n| (1..=253402300799).contains(n)),
    })
}

pub fn subscription_url(input: &str) -> Result<url::Url, SubscriptionError> {
    let url = url::Url::parse(input.trim()).map_err(|_| SubscriptionError::InvalidUrl)?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(SubscriptionError::InvalidUrl);
    }
    Ok(url)
}

pub async fn fetch_feed(url: &str, timeout: Duration) -> Result<Feed, SubscriptionError> {
    let url = subscription_url(url)?;
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .referer(false)
        .user_agent(concat!("clash.meta Pappus/", env!("CARGO_PKG_VERSION")))
        .build()?;
    let mut response = client.get(url).send().await?.error_for_status()?;
    if response
        .content_length()
        .is_some_and(|n| n > MAX_BYTES as u64)
    {
        return Err(SubscriptionError::TooLarge);
    }
    let info = response
        .headers()
        .get("subscription-userinfo")
        .and_then(|h| h.to_str().ok())
        .and_then(usage);
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err(SubscriptionError::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    tokio::task::spawn_blocking(move || {
        let mut body = bytes;
        if body.starts_with(&[0x1f, 0x8b]) {
            let mut inflated = Vec::new();
            flate2::read::GzDecoder::new(&body[..])
                .take(MAX_BYTES as u64 + 1)
                .read_to_end(&mut inflated)
                .map_err(|_| SubscriptionError::Empty)?;
            if inflated.len() > MAX_BYTES {
                return Err(SubscriptionError::TooLarge);
            }
            body = inflated;
        }
        let mut feed =
            parse_feed(std::str::from_utf8(&body).map_err(|_| SubscriptionError::Empty)?)?;
        feed.usage = info;
        Ok(feed)
    })
    .await
    .map_err(|_| SubscriptionError::Empty)?
}

pub async fn fetch_subscription(
    url: &str,
    timeout: Duration,
) -> Result<Vec<Server>, SubscriptionError> {
    Ok(fetch_feed(url, timeout).await?.nodes)
}

pub fn parse_subscription_body(body: &str) -> Result<Vec<Server>, SubscriptionError> {
    Ok(parse_feed(body)?.nodes)
}

fn parse_feed(body: &str) -> Result<Feed, SubscriptionError> {
    let raw = body.trim().trim_start_matches('\u{feff}').trim();
    let decoded = if !raw.contains(':') {
        let compact = raw.split_whitespace().collect::<String>();
        [STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD]
            .iter()
            .find_map(|codec| String::from_utf8(codec.decode(&compact).ok()?).ok())
    } else {
        None
    };
    let text = decoded
        .as_deref()
        .unwrap_or(raw)
        .trim_start_matches('\u{feff}');
    let mut feed = Feed {
        nodes: vec![],
        skipped: 0,
        usage: None,
    };
    let mut add = |candidate: Option<Server>| {
        if let Some(mut n) = candidate {
            n.host = n.host.trim().trim_matches(['[', ']']).into();
            if n.name.trim().is_empty() {
                n.name = n.host.clone();
            }
            if crate::server::validate_server(&n).is_ok()
                && !n.host.contains(char::is_whitespace)
                && matches!(
                    n.network.as_deref(),
                    None | Some("tcp" | "ws" | "grpc" | "http" | "")
                )
                && (n.security.as_deref() != Some("reality") || n.reality_public_key.is_some())
                && (n.type_ != ServerType::Hysteria2
                    || n.obfs.is_none()
                    || (n.obfs.as_deref() == Some("salamander") && n.obfs_password.is_some()))
            {
                feed.nodes.push(n);
                return;
            }
        }
        feed.skipped += 1;
    };
    if text
        .lines()
        .any(|line| line.trim_start().starts_with("proxies:"))
        || text.trim_start().starts_with('{')
    {
        let profile: crate::clash::Profile =
            serde_yaml_ng::from_str(text).map_err(|_| SubscriptionError::Empty)?;
        for proxy in profile.proxies {
            add(crate::clash::parse(&proxy));
        }
    } else {
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
                continue;
            }
            add(parse_share_link(line).ok());
        }
    }
    if feed.nodes.is_empty() {
        Err(SubscriptionError::Empty)
    } else {
        Ok(feed)
    }
}

pub fn apply_feed(sub: &mut Subscription, feed: Feed) {
    sub.usage = feed.usage;
    sub.skipped = feed.skipped;
    merge_nodes(sub, feed.nodes);
}

pub fn merge_nodes(sub: &mut Subscription, mut nodes: Vec<Server>) {
    // Preserve a selection across reorder and credential changes without using
    // credentials as identifiers. Never reuse an id from a different feed.
    let key = |s: &Server| (s.type_ as u8, s.host.to_lowercase(), s.port, s.name.clone());
    let mut old = HashMap::new();
    for node in sub.nodes.drain(..).rev() {
        if !node.id.is_empty() {
            old.entry(key(&node)).or_insert_with(Vec::new).push(node.id);
        }
    }
    for n in &mut nodes {
        n.id = old
            .get_mut(&key(n))
            .and_then(Vec::pop)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    }
    sub.nodes = nodes;
    sub.updated_at = Some(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_default(),
    );
}

/// 判断订阅是否到期需要自动刷新；hours=0 表示关闭自动刷新。
pub fn is_due(sub: &Subscription, hours: u32) -> bool {
    if hours == 0 {
        return false;
    }
    let Some(ts) = sub.updated_at.as_ref().and_then(|s| s.parse::<u64>().ok()) else {
        return true;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    now.saturating_sub(ts) >= u64::from(hours) * 3600
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::Subscription;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    fn serve(body: String) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            for stream in listener.incoming().take(1) {
                let mut stream = stream.unwrap();
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        (format!("http://{addr}/sub"), handle)
    }

    #[test]
    fn parse_plain_lines() {
        let body =
            "ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#a\ntrojan://pw@5.6.7.8:443#b\n#comment\n";
        let nodes = parse_subscription_body(body).unwrap();
        assert_eq!(nodes.len(), 2);
    }

    #[test]
    fn parse_base64_body() {
        let plain = "ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#a\n";
        let b64 = base64::engine::general_purpose::STANDARD.encode(plain);
        let nodes = parse_subscription_body(&b64).unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].host, "1.2.3.4");
    }

    #[test]
    fn empty_body_errors() {
        assert!(matches!(
            parse_subscription_body(""),
            Err(SubscriptionError::Empty)
        ));
    }

    #[tokio::test]
    async fn fetch_from_local_server() {
        let body = "ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#a\n".to_string();
        let (url, handle) = serve(body);
        let nodes = fetch_subscription(&url, Duration::from_secs(3))
            .await
            .unwrap();
        assert_eq!(nodes.len(), 1);
        handle.join().unwrap();
    }

    #[test]
    fn merge_updates_nodes_and_timestamp() {
        let mut sub = Subscription {
            id: "s1".into(),
            name: "n".into(),
            url: "http://x".into(),
            nodes: Vec::new(),
            updated_at: None,
            skipped: 0,
            usage: None,
        };
        let nodes = parse_subscription_body("ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388#a").unwrap();
        merge_nodes(&mut sub, nodes.clone());
        assert_eq!(sub.nodes.len(), 1);
        assert!(sub.updated_at.is_some());
    }

    #[test]
    fn auto_refresh_due_logic() {
        let sub = Subscription {
            id: "s".into(),
            name: "n".into(),
            url: "http://x".into(),
            nodes: Vec::new(),
            updated_at: None,
            skipped: 0,
            usage: None,
        };
        assert!(is_due(&sub, 12));
        assert!(!is_due(&sub, 0));
        let mut fresh = sub.clone();
        fresh.updated_at = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
                .to_string(),
        );
        assert!(!is_due(&fresh, 12));
        let mut old = sub;
        old.updated_at = Some(
            (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
                - 60 * 60 * 24)
                .to_string(),
        );
        assert!(is_due(&old, 12));
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;
    use crate::backend::config::build_singbox_config;
    use crate::config::model::AppConfig;
    use crate::server::select_server;
    use std::path::Path;

    fn subscription() -> Subscription {
        Subscription {
            id: uuid::Uuid::new_v4().to_string(),
            name: "demo".into(),
            url: "https://example.org".into(),
            nodes: vec![],
            updated_at: None,
            skipped: 0,
            usage: None,
        }
    }

    #[test]
    fn clash_profile_converts_only_supported_nodes() {
        let input = r#"
mixed-port: 1
external-controller: 0.0.0.0:9000
proxies:
  - {name: 東京, type: ss, server: ss.example, port: '8388', cipher: aes-128-gcm, password: 901234}
  - name: TLS
    type: trojan
    server: a.example
    password: 'word'
    port: 443
    network: ws
    sni: edge.example
    ws-opts: {path: /stream, headers: {Host: edge.example}}
    alpn: [http/1.1]
  - {name: Reality, type: vless, server: b.example, port: 443, uuid: 12345678-1234-1234-1234-1234567890ab, tls: true, servername: cdn.example, client-fingerprint: chrome, reality-opts: {public-key: mBPW6Nw0MxW3ysJ1nu-COQxgvNfis_KS9FnnBbN-lW0, short-id: '00ff'}}
  - {name: VM, type: vmess, server: c.example, port: 443, cipher: auto, uuid: 12345678-1234-1234-1234-1234567890ab, alterId: 0, network: grpc, grpc-opts: {grpc-service-name: edge}, tls: true}
  - {name: HY, type: hysteria2, server: d.example, port: 8443, password: word, obfs: salamander, obfs-password: test, skip-cert-verify: true}
  - {name: ignored, type: ssr, port: 8888}
  - {type: ss, port: 70000, server: a}
  - {type: trojan, network: unsupported, port: 1, server: a, password: bad}
proxy-groups: [{name: select, type: select, proxies: [東京]}]
rules: [MATCH,DIRECT]
"#;
        let feed = parse_feed(input).unwrap();
        assert_eq!((feed.nodes.len(), feed.skipped), (5, 3));
        assert_eq!(feed.nodes[0].password, "901234");
        let mut sub = subscription();
        apply_feed(&mut sub, feed);
        let mut cfg = AppConfig::default();
        cfg.subscriptions.push(sub.clone());
        cfg.proxy.udp = false;
        let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/sing-box/sing-box");
        for node in &sub.nodes {
            select_server(&mut cfg, &node.id).unwrap();
            let config = build_singbox_config(&cfg).unwrap();
            assert_eq!(config["inbounds"][0]["listen_port"], 1080);
            let outbound = &config["outbounds"][0];
            assert_eq!(outbound["server"], node.host);
            match node.type_ {
                ServerType::Trojan => {
                    assert_eq!(outbound["transport"]["headers"]["Host"], "edge.example")
                }
                ServerType::Vless => assert_eq!(outbound["tls"]["reality"]["short_id"], "00ff"),
                ServerType::Vmess => assert_eq!(outbound["transport"]["service_name"], "edge"),
                ServerType::Hysteria2 => assert_eq!(outbound["tls"]["insecure"], true),
                _ => {}
            }
            if bin.is_file() {
                let tmp = tempfile::tempdir().unwrap();
                let file = tmp.path().join("profile.json");
                std::fs::write(&file, serde_json::to_vec(&config).unwrap()).unwrap();
                let result = std::process::Command::new(&bin)
                    .args(["check", "-c"])
                    .arg(&file)
                    .output()
                    .unwrap();
                assert!(
                    result.status.success(),
                    "{}: {}",
                    node.name,
                    String::from_utf8_lossy(&result.stderr)
                );
            }
        }
    }

    #[test]
    fn wrapped_base64_alias_unicode_and_stable_selection() {
        let body = "hy2://p%40ss@a.example:7443#%E9%A6%99%E6%B8%AF\ntrojan://word@b.example:443#B";
        let s = URL_SAFE_NO_PAD.encode(body);
        let lines = format!("\u{feff}{}\r\n{}", &s[..9], &s[9..]);
        let nodes = parse_subscription_body(&lines).unwrap();
        assert_eq!(nodes[0].name, "香港");
        assert_eq!(nodes[0].password, "p@ss");
        let mut a = subscription();
        let mut b = subscription();
        merge_nodes(&mut a, nodes.clone());
        merge_nodes(&mut b, nodes.clone());
        let id = a.nodes[0].id.clone();
        assert!(!id.is_empty());
        assert_ne!(b.nodes[0].id, id);
        let mut updated = nodes;
        updated[0].password = "rotated".into();
        updated.reverse();
        merge_nodes(&mut a, updated);
        assert_eq!(a.nodes[1].id, id);
        assert_eq!(a.nodes[1].password, "rotated");
    }

    #[test]
    fn invalid_documents_do_not_replace_nodes_or_leak_urls() {
        assert!(parse_feed("proxies: [").is_err());
        assert!(parse_feed("<html>Login</html>").is_err());
        assert!(parse_feed("proxies: [{type: invalid}]").is_err());
        assert!(subscription_url("file:///tmp/key").is_err());
        assert!(subscription_url("https://example.org/u?id=1").is_ok());
        let err = subscription_url("not-a-url?token=secret")
            .unwrap_err()
            .to_string();
        assert!(!err.contains("secret"));
        let data = usage("download=321; upload=31; total=1000; expire=0").unwrap();
        assert_eq!(
            (data.used, data.total, data.expire),
            (352, Some(1000), None)
        );
    }
}
