use crate::config::model::{Server, Subscription};
use crate::share_link::parse_share_link;
use base64::Engine as _;
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SubscriptionError {
    #[error("http: {0}")]
    Http(String),
    #[error("timeout")]
    Timeout,
    #[error("no nodes parsed from subscription")]
    Empty,
}

pub async fn fetch_subscription(
    url: &str,
    timeout: Duration,
) -> Result<Vec<Server>, SubscriptionError> {
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .user_agent("pappus/0.1")
        .build()
        .map_err(|e| SubscriptionError::Http(e.to_string()))?;
    let text = client
        .get(url)
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                SubscriptionError::Timeout
            } else {
                SubscriptionError::Http(e.to_string())
            }
        })?
        .error_for_status()
        .map_err(|e| SubscriptionError::Http(e.to_string()))?
        .text()
        .await
        .map_err(|e| SubscriptionError::Http(e.to_string()))?;
    parse_subscription_body(&text)
}

pub fn parse_subscription_body(body: &str) -> Result<Vec<Server>, SubscriptionError> {
    let trimmed = body.trim();
    if !trimmed.is_empty() && !trimmed.contains('\n') {
        if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(trimmed) {
            if let Ok(text) = String::from_utf8(decoded) {
                return parse_lines(&text);
            }
        }
    }
    parse_lines(trimmed)
}

fn parse_lines(text: &str) -> Result<Vec<Server>, SubscriptionError> {
    let mut servers = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if let Ok(s) = parse_share_link(line) {
            servers.push(s);
        }
    }
    if servers.is_empty() {
        Err(SubscriptionError::Empty)
    } else {
        Ok(servers)
    }
}

pub fn merge_nodes(sub: &mut Subscription, nodes: Vec<Server>) {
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
