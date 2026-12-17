use crate::config::model::{AppConfig, Server, ServerType};
use std::time::Duration;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("server not found: {0}")]
    NotFound(String),
    #[error("invalid server: {0}")]
    Invalid(String),
}

pub fn validate_server(s: &Server) -> Result<(), ServerError> {
    if s.name.trim().is_empty() {
        return Err(ServerError::Invalid("name is required".into()));
    }
    if s.host.trim().is_empty() {
        return Err(ServerError::Invalid("host is required".into()));
    }
    if s.port == 0 {
        return Err(ServerError::Invalid("port must be 1..=65535".into()));
    }
    if s.password.is_empty() && !matches!(s.type_, ServerType::Vless | ServerType::Vmess) {
        return Err(ServerError::Invalid("password is required".into()));
    }
    if s.type_ == ServerType::Shadowsocks && s.cipher.as_deref().unwrap_or("").is_empty() {
        return Err(ServerError::Invalid(
            "cipher is required for shadowsocks".into(),
        ));
    }
    if matches!(s.type_, ServerType::Vless | ServerType::Vmess)
        && s.uuid.as_deref().unwrap_or("").is_empty()
    {
        return Err(ServerError::Invalid(
            "uuid is required for this protocol".into(),
        ));
    }
    if matches!(s.type_, ServerType::Tuic | ServerType::WireGuard) {
        return Err(ServerError::Invalid("protocol not supported yet".into()));
    }
    Ok(())
}

pub fn add_server(cfg: &mut AppConfig, mut s: Server) -> Result<Server, ServerError> {
    validate_server(&s)?;
    if s.id.is_empty() {
        s.id = Uuid::new_v4().to_string();
    }
    if cfg.all_servers().any(|n| n.id == s.id) {
        return Err(ServerError::Invalid("duplicate id".into()));
    }
    if cfg.selected_server.is_none() {
        cfg.selected_server = Some(s.id.clone());
    }
    cfg.servers.push(s.clone());
    Ok(s)
}

pub fn update_server(cfg: &mut AppConfig, s: Server) -> Result<(), ServerError> {
    validate_server(&s)?;
    let idx = cfg
        .servers
        .iter()
        .position(|x| x.id == s.id)
        .ok_or_else(|| ServerError::NotFound(s.id.clone()))?;
    cfg.servers[idx] = s;
    Ok(())
}

pub fn remove_server(cfg: &mut AppConfig, id: &str) -> Result<(), ServerError> {
    let idx = cfg
        .servers
        .iter()
        .position(|x| x.id == id)
        .ok_or_else(|| ServerError::NotFound(id.to_string()))?;
    cfg.servers.remove(idx);
    if cfg.selected_server.as_deref() == Some(id) {
        cfg.selected_server = None;
    }
    Ok(())
}

pub fn select_server(cfg: &mut AppConfig, id: &str) -> Result<(), ServerError> {
    if !cfg.all_servers().any(|x| x.id == id) {
        return Err(ServerError::NotFound(id.to_string()));
    }
    cfg.selected_server = Some(id.to_string());
    Ok(())
}

pub fn selected_server(cfg: &AppConfig) -> Option<&Server> {
    cfg.selected_server
        .as_ref()
        .and_then(|id| cfg.all_servers().find(|s| &s.id == id))
}

#[derive(Debug, Error)]
pub enum LatencyError {
    #[error("connect failed: {0}")]
    Connect(String),
    #[error("timeout")]
    Timeout,
}

pub async fn test_latency(
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<Duration, LatencyError> {
    let start = std::time::Instant::now();
    let fut = tokio::net::TcpStream::connect((host, port));
    match tokio::time::timeout(timeout, fut).await {
        Ok(Ok(_)) => Ok(start.elapsed()),
        Ok(Err(e)) => Err(LatencyError::Connect(e.to_string())),
        Err(_) => Err(LatencyError::Timeout),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::model::{AppConfig, Server, ServerType};

    fn sample() -> Server {
        Server {
            id: String::new(),
            type_: ServerType::Trojan,
            name: "test".into(),
            host: "example.com".into(),
            port: 443,
            password: "pw".into(),
            cipher: None,
            sni: None,
            udp: true,
            insecure: false,
            ..Default::default()
        }
    }

    #[test]
    fn add_assigns_uuid_and_selects() {
        let mut cfg = AppConfig::default();
        let s = add_server(&mut cfg, sample()).unwrap();
        assert!(!s.id.is_empty());
        assert_eq!(cfg.selected_server.as_deref(), Some(s.id.as_str()));
        select_server(&mut cfg, &s.id).unwrap();
        assert_eq!(selected_server(&cfg).unwrap().id, s.id);
    }

    #[test]
    fn update_and_remove() {
        let mut cfg = AppConfig::default();
        let s = add_server(&mut cfg, sample()).unwrap();
        let mut edited = s.clone();
        edited.name = "renamed".into();
        update_server(&mut cfg, edited.clone()).unwrap();
        assert_eq!(cfg.servers[0].name, "renamed");
        remove_server(&mut cfg, &edited.id).unwrap();
        assert!(cfg.servers.is_empty());
        assert!(cfg.selected_server.is_none());
    }

    #[test]
    fn validate_rejects_blank_and_missing_cipher() {
        let mut bad = sample();
        bad.name = "  ".into();
        assert!(matches!(
            validate_server(&bad),
            Err(ServerError::Invalid(_))
        ));
        bad.name = "ok".into();
        bad.type_ = ServerType::Shadowsocks;
        assert!(matches!(
            validate_server(&bad),
            Err(ServerError::Invalid(_))
        ));
        bad.cipher = Some("aes-256-gcm".into());
        assert!(validate_server(&bad).is_ok());
    }

    #[tokio::test]
    async fn latency_ok_against_local_listener() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            loop {
                let (mut sock, _) = listener.accept().await.unwrap();
                let _ = tokio::io::AsyncReadExt::read(&mut sock, &mut [0u8; 1]).await;
            }
        });
        let d = test_latency("127.0.0.1", addr.port(), std::time::Duration::from_secs(2)).await;
        assert!(d.is_ok());
        handle.abort();
    }
}
