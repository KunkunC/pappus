use base64::Engine;
use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, RwLock};
use thiserror::Error;
use tokio::sync::watch;

#[derive(Debug, Error)]
pub enum PacError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid rule: {0}")]
    InvalidRule(String),
    #[error("invalid gfwlist: {0}")]
    InvalidGfw(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleAction {
    Proxy,
    Direct,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    Domain { host: String, action: RuleAction },
    DomainSuffix { suffix: String, action: RuleAction },
    IpCidr { cidr: String, action: RuleAction },
}

pub fn parse_user_rule(line: &str) -> Result<Rule, PacError> {
    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    if parts.len() != 3 {
        return Err(PacError::InvalidRule(line.into()));
    }
    let action = match parts[2] {
        "PROXY" => RuleAction::Proxy,
        "DIRECT" => RuleAction::Direct,
        _ => return Err(PacError::InvalidRule(line.into())),
    };
    match parts[0] {
        "DOMAIN-SUFFIX" => Ok(Rule::DomainSuffix {
            suffix: parts[1].into(),
            action,
        }),
        "DOMAIN" => Ok(Rule::Domain {
            host: parts[1].into(),
            action,
        }),
        "IP-CIDR" => Ok(Rule::IpCidr {
            cidr: parts[1].into(),
            action,
        }),
        _ => Err(PacError::InvalidRule(line.into())),
    }
}

pub fn load_gfwlist(path: &Path) -> Result<HashSet<String>, PacError> {
    let raw = std::fs::read_to_string(path)?;
    // GFWList 官方格式为每 76 字符换行的标准 base64，解码前去掉全部空白
    let compact: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(compact)
        .map_err(|_| PacError::InvalidGfw("base64 decode failed".into()))?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('!') && !l.starts_with('['))
        .map(|l| l.to_string())
        .collect())
}

pub fn cidr_to_netmask(cidr: &str) -> Result<(String, String), PacError> {
    let (ip, prefix) = cidr
        .split_once('/')
        .ok_or_else(|| PacError::InvalidRule(cidr.into()))?;
    let prefix: u32 = prefix
        .parse()
        .map_err(|_| PacError::InvalidRule(cidr.into()))?;
    if prefix > 32 {
        return Err(PacError::InvalidRule(cidr.into()));
    }
    let mask = if prefix == 0 {
        0u32
    } else {
        u32::MAX << (32 - prefix)
    };
    Ok((ip.to_string(), std::net::Ipv4Addr::from(mask).to_string()))
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn build_pac(
    proxy_host: &str,
    proxy_port: u16,
    gfwlist: &HashSet<String>,
    rules: &[Rule],
) -> String {
    let mut lines = Vec::new();
    lines.push("function FindProxyForURL(url, host) {".to_string());
    lines.push("  if (isPlainHostName(host)) return \"DIRECT\";".to_string());
    for rule in rules {
        match rule {
            Rule::Domain { host, action } => {
                lines.push(format!(
                    "  if (host == \"{}\") return \"{}\";",
                    esc(host),
                    match action {
                        RuleAction::Proxy => format!("PROXY {proxy_host}:{proxy_port}"),
                        RuleAction::Direct => "DIRECT".into(),
                    }
                ));
            }
            Rule::DomainSuffix { suffix, action } => {
                lines.push(format!(
                    "  if (shExpMatch(host, \"*{}\") || host == \"{}\") return \"{}\";",
                    esc(suffix),
                    esc(suffix),
                    match action {
                        RuleAction::Proxy => format!("PROXY {proxy_host}:{proxy_port}"),
                        RuleAction::Direct => "DIRECT".into(),
                    }
                ));
            }
            Rule::IpCidr { cidr, action } => {
                if let Ok((ip, mask)) = cidr_to_netmask(cidr) {
                    lines.push(format!(
                        "  if (isInNet(host, \"{}\", \"{}\")) return \"{}\";",
                        ip,
                        mask,
                        match action {
                            RuleAction::Proxy => format!("PROXY {proxy_host}:{proxy_port}"),
                            RuleAction::Direct => "DIRECT".into(),
                        }
                    ));
                }
            }
        }
    }
    for domain in gfwlist {
        lines.push(format!(
            "  if (shExpMatch(host, \"*{}\") || host == \"{}\") return \"PROXY {proxy_host}:{proxy_port}\";",
            esc(domain),
            esc(domain)
        ));
    }
    lines.push("  return \"DIRECT\";".to_string());
    lines.push("}".to_string());
    lines.join("\n")
}

pub struct PacServer {
    addr: SocketAddr,
}

impl PacServer {
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn start(
        addr: SocketAddr,
        pac: Arc<RwLock<String>>,
    ) -> Result<(Self, watch::Sender<bool>), PacError> {
        let listener = TcpListener::bind(addr)?;
        let bound = listener.local_addr()?;
        let (tx, rx) = watch::channel(false);
        std::thread::spawn(move || {
            listener.set_nonblocking(true).ok();
            let mut conns = Vec::new();
            loop {
                if *rx.borrow() {
                    break;
                }
                match listener.accept() {
                    Ok((stream, _)) => {
                        stream.set_nonblocking(true).ok();
                        let pac = pac.clone();
                        let handle = std::thread::spawn(move || handle_conn(stream, pac));
                        conns.retain(|h: &std::thread::JoinHandle<()>| !h.is_finished());
                        conns.push(handle);
                    }
                    Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
                }
            }
        });
        Ok((Self { addr: bound }, tx))
    }
}

fn handle_conn(mut stream: TcpStream, pac: Arc<RwLock<String>>) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let mut buf = [0u8; 4096];
    let mut request = Vec::new();
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => request.extend_from_slice(&buf[..n]),
        }
    }
    let head = String::from_utf8_lossy(&request);
    let (status, body) = if head.starts_with("GET /proxy.pac") {
        let content = pac.read().map(|g| g.clone()).unwrap_or_default();
        (
            "HTTP/1.1 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nCache-Control: no-store\r\nContent-Length: "
                .to_string()
                + &content.len().to_string()
                + "\r\nConnection: close\r\n\r\n",
            content,
        )
    } else {
        (
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
            String::new(),
        )
    };
    let _ = stream.write_all(status.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, RwLock};

    #[test]
    fn parse_rules() {
        assert_eq!(
            parse_user_rule("DOMAIN-SUFFIX,example.com,PROXY").unwrap(),
            Rule::DomainSuffix {
                suffix: "example.com".into(),
                action: RuleAction::Proxy
            }
        );
        assert_eq!(
            parse_user_rule("DOMAIN,foo.test,DIRECT").unwrap(),
            Rule::Domain {
                host: "foo.test".into(),
                action: RuleAction::Direct
            }
        );
        assert_eq!(
            parse_user_rule("IP-CIDR,10.0.0.0/8,DIRECT").unwrap(),
            Rule::IpCidr {
                cidr: "10.0.0.0/8".into(),
                action: RuleAction::Direct
            }
        );
        assert!(parse_user_rule("BOGUS,x,y").is_err());
    }

    #[test]
    fn pac_contains_rules_and_port() {
        let mut gfw = std::collections::HashSet::new();
        gfw.insert("google.com".into());
        let rules = vec![
            Rule::DomainSuffix {
                suffix: "github.com".into(),
                action: RuleAction::Proxy,
            },
            Rule::DomainSuffix {
                suffix: "cn.test".into(),
                action: RuleAction::Direct,
            },
        ];
        let pac = build_pac("127.0.0.1", 1080, &gfw, &rules);
        assert!(pac.contains("google.com"));
        assert!(pac.contains("github.com"));
        assert!(pac.contains("PROXY 127.0.0.1:1080"));
        assert!(pac.contains("cn.test"));
    }

    #[test]
    fn cidr_to_netmask() {
        assert_eq!(
            super::cidr_to_netmask("1.2.3.0/24").unwrap(),
            ("1.2.3.0".into(), "255.255.255.0".into())
        );
    }

    #[tokio::test]
    async fn pac_server_serves_file() {
        let pac = Arc::new(RwLock::new(
            "function FindProxyForURL(){return \"DIRECT\";}".to_string(),
        ));
        let addr = "127.0.0.1:0".parse().unwrap();
        let (server, shutdown) = PacServer::start(addr, pac).unwrap();
        let url = format!("http://{}/proxy.pac", server.addr());
        let body = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            let resp = reqwest::get(&url).await.unwrap();
            resp.text().await.unwrap()
        })
        .await
        .unwrap();
        assert!(body.contains("FindProxyForURL"));
        let _ = shutdown.send(true);
    }

    #[test]
    fn load_gfwlist_accepts_multiline_base64() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gfwlist.txt");
        let encoded = base64::engine::general_purpose::STANDARD.encode("google.com\ngithub.com\n");
        // 官方格式：每 76 字符换行
        let wrapped = encoded
            .as_bytes()
            .chunks(76)
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&path, wrapped).unwrap();
        let set = load_gfwlist(&path).unwrap();
        assert!(set.contains("google.com"));
        assert!(set.contains("github.com"));
    }
}
