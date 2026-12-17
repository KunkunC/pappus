use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TrafficError {
    #[error("http: {0}")]
    Http(String),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TrafficTotals {
    pub up: u64,
    pub down: u64,
}

/// clash_api 端口：默认 mixed_port+1，与 PAC 端口冲突时再 +1。
pub fn clash_api_port(mixed: u16, pac: u16) -> u16 {
    let mut p = mixed.checked_add(1).unwrap_or(9090);
    if p == pac {
        p = p.checked_add(1).unwrap_or(9090);
    }
    p
}

/// 从 sing-box clash_api /traffic 读取当前速率（字节/秒）。
pub async fn fetch_traffic(port: u16) -> Result<TrafficTotals, TrafficError> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|e| TrafficError::Http(e.to_string()))?;
    let mut resp = client
        .get(format!("http://127.0.0.1:{port}/traffic"))
        .send()
        .await
        .map_err(|e| TrafficError::Http(e.to_string()))?;
    // /traffic 是 SSE 流，持续推送 JSON 行；只读前几个 chunk 解析第一条即可
    let mut buf = Vec::new();
    for _ in 0..8 {
        match resp.chunk().await {
            Ok(Some(c)) => {
                buf.extend_from_slice(&c);
                if let Some(t) = parse_traffic_line(&buf) {
                    return Ok(t);
                }
            }
            _ => break,
        }
    }
    Err(TrafficError::Http("no traffic data received".into()))
}

fn parse_traffic_line(buf: &[u8]) -> Option<TrafficTotals> {
    let text = String::from_utf8_lossy(buf);
    for line in text.lines() {
        let mut line = line.trim();
        if let Some(rest) = line.strip_prefix("data:") {
            line = rest.trim();
        }
        if !line.starts_with('{') {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
            return Some(TrafficTotals {
                up: v["up"].as_u64().unwrap_or(0),
                down: v["down"].as_u64().unwrap_or(0),
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clash_port_avoids_pac_collision() {
        assert_eq!(clash_api_port(1087, 8090), 1088);
        assert_eq!(clash_api_port(1087, 1088), 1089);
        assert_eq!(clash_api_port(65535, 9090), 9091);
    }

    #[test]
    fn parses_sse_traffic_line() {
        let buf = b"{\"up\":12,\"down\":34}\n{\"up\":50,\"down\":60}\n";
        let t = parse_traffic_line(buf).unwrap();
        assert_eq!((t.up, t.down), (12, 34));
    }
}
