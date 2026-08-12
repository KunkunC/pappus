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

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GfwRules {
    /// 走代理的域名后缀（已剥离 ABP 前缀，如 `||google.com` -> `google.com`）
    pub proxy: HashSet<String>,
    /// @@ 例外规则：直连的域名后缀
    pub direct: HashSet<String>,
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

pub fn load_gfwlist(path: &Path) -> Result<GfwRules, PacError> {
    let raw = std::fs::read_to_string(path)?;
    // GFWList 官方格式为每 76 字符换行的标准 base64，解码前去掉全部空白
    let compact: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(compact)
        .map_err(|_| PacError::InvalidGfw("base64 decode failed".into()))?;
    let text = String::from_utf8_lossy(&bytes);
    let mut gfw = GfwRules::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('!') || line.starts_with('[') {
            continue;
        }
        // 纯正则规则（/.../）无法映射为域名，跳过
        if line.starts_with('/') && line.ends_with('/') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("@@") {
            if let Some(domain) = extract_abp_domain(rest) {
                gfw.direct.insert(domain);
            }
            continue;
        }
        if let Some(domain) = extract_abp_domain(line) {
            gfw.proxy.insert(domain);
        }
    }
    Ok(gfw)
}

/// 从 AdblockPlus 过滤规则中提取域名（剥离 `||`、`|http://`、`|https://`、`|` 前缀
/// 以及路径/端口/`^`/`$` 等后缀）。
fn extract_abp_domain(line: &str) -> Option<String> {
    let mut s = line;
    for prefix in ["|http://", "|https://", "||", "|"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }
    let host = s
        .split(['/', ':', '^', '$', '*', '?', '='])
        .next()
        .unwrap_or("")
        .trim_matches(|c: char| c == '.' || c == '*');
    let host = host.to_lowercase();
    if host.is_empty() || !host.contains('.') {
        return None;
    }
    Some(host)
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

fn join_keys(set: &HashSet<String>) -> String {
    set.iter()
        .map(|k| format!("\"{}\":1", esc(k)))
        .collect::<Vec<_>>()
        .join(",")
}

pub fn build_pac(proxy_host: &str, proxy_port: u16, gfw: &GfwRules, rules: &[Rule]) -> String {
    let mut lines = Vec::new();
    lines.push("function FindProxyForURL(url, host) {".to_string());
    // 内网/私有网段/.local 直连快通道，避免请求挤进 GFWList 判断链
    lines.push(
        "  if (isPlainHostName(host) || dnsDomainIs(host, \".local\") \
         || isInNet(host, \"10.0.0.0\", \"255.0.0.0\") \
         || isInNet(host, \"172.16.0.0\", \"255.240.0.0\") \
         || isInNet(host, \"192.168.0.0\", \"255.255.0.0\") \
         || isInNet(host, \"169.254.0.0\", \"255.255.0.0\") \
         || isInNet(host, \"127.0.0.0\", \"255.0.0.0\")) return \"DIRECT\";"
            .to_string(),
    );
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
    // 后缀查表：逐级剥离子域名在 PROXY_MAP 中查找
    lines.push("  var s = host;".to_string());
    lines.push("  while (s) {".to_string());
    lines.push(format!(
        "    if (PROXY_MAP[s]) return \"PROXY {proxy_host}:{proxy_port}\";"
    ));
    lines.push("    var i = s.indexOf(\".\"); if (i < 0) break; s = s.slice(i + 1);".to_string());
    lines.push("  }".to_string());
    lines.push("  if (DIRECT_MAP[host]) return \"DIRECT\";".to_string());
    lines.push("  return \"DIRECT\";".to_string());
    lines.push("}".to_string());
    lines.push(format!("var PROXY_MAP = {{{}}};", join_keys(&gfw.proxy)));
    lines.push(format!("var DIRECT_MAP = {{{}}};", join_keys(&gfw.direct)));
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
        let gfw = GfwRules {
            proxy: ["google.com".into()].into_iter().collect(),
            direct: ["cn.example".into()].into_iter().collect(),
        };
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
        assert!(pac.contains("\"google.com\":1"));
        assert!(pac.contains("\"cn.example\":1"));
        assert!(pac.contains("github.com"));
        assert!(pac.contains("PROXY 127.0.0.1:1080"));
        assert!(pac.contains(".local"));
        assert!(pac.contains("192.168.0.0"));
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
    fn load_gfwlist_parses_abp_and_multiline_base64() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gfwlist.txt");
        let plain = "||google.com\n@@||example.com\n|http://85.17.73.31/\n!!comment\n/^https?:\\/\\/regex\\.test/$\n";
        let encoded = base64::engine::general_purpose::STANDARD.encode(plain);
        // 官方格式：每 76 字符换行
        let wrapped = encoded
            .as_bytes()
            .chunks(76)
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(&path, wrapped).unwrap();
        let gfw = load_gfwlist(&path).unwrap();
        assert!(gfw.proxy.contains("google.com"));
        assert!(gfw.proxy.contains("85.17.73.31"));
        assert!(!gfw.proxy.contains("||google.com"));
        assert!(gfw.direct.contains("example.com"));
        assert!(!gfw.proxy.contains("regex.test"));
    }

    #[test]
    fn real_gfwlist_is_parsed_and_compact() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/gfwlist.txt");
        if !path.exists() {
            eprintln!("skipped: gfwlist not present");
            return;
        }
        let gfw = load_gfwlist(&path).unwrap();
        assert!(gfw.proxy.len() > 1000, "proxy rules={}", gfw.proxy.len());
        assert!(!gfw.proxy.contains("||google.com"));
        assert!(gfw.proxy.contains("google.com"));
        let pac = build_pac("127.0.0.1", 1080, &gfw, &[]);
        assert!(pac.contains("\"google.com\":1"));
        assert!(pac.len() < 300_000, "pac too large: {} bytes", pac.len());
        eprintln!(
            "PAC stats: proxy_suffixes={} direct_suffixes={} bytes={} lines={}",
            gfw.proxy.len(),
            gfw.direct.len(),
            pac.len(),
            pac.lines().count()
        );
        let out = std::path::Path::new("/tmp/pappus-pac-current.js");
        std::fs::write(out, &pac).unwrap();
        eprintln!("PAC written to {}", out.display());
    }
}
