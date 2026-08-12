use crate::config::model::ProxyMode;
use std::net::SocketAddr;
use std::process::Command;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SystemProxyError {
    #[error("unsupported desktop environment")]
    UnsupportedDesktop,
    #[error("command failed: {0}")]
    CommandFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemProxyKind {
    MacOS,
    GSettings,
    Kde,
    Unsupported,
}

#[derive(Debug, Clone)]
pub struct Endpoints {
    pub mixed: SocketAddr,
    pub pac: SocketAddr,
}

pub trait SystemProxy: Send + Sync {
    fn apply(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<(), SystemProxyError>;
    fn clear(&self) -> Result<(), SystemProxyError>;
    /// 检查系统代理当前是否与目标模式一致（默认认为一致，macOS 实现真实检查）
    fn matches(&self, _mode: &ProxyMode, _endpoints: &Endpoints) -> Result<bool, SystemProxyError> {
        Ok(true)
    }
}

#[cfg(not(target_os = "macos"))]
fn detect_desktop(desktop: &str) -> SystemProxyKind {
    let desktop = desktop.to_ascii_lowercase();
    if desktop.contains("gnome") {
        SystemProxyKind::GSettings
    } else if desktop.contains("kde") || desktop.contains("plasma") {
        SystemProxyKind::Kde
    } else {
        SystemProxyKind::Unsupported
    }
}

pub fn detect() -> SystemProxyKind {
    #[cfg(target_os = "macos")]
    {
        SystemProxyKind::MacOS
    }
    #[cfg(not(target_os = "macos"))]
    {
        detect_desktop(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
    }
}

pub fn default_proxy() -> Result<Box<dyn SystemProxy>, SystemProxyError> {
    match detect() {
        SystemProxyKind::MacOS => Ok(Box::new(MacSystemProxy)),
        SystemProxyKind::GSettings => Ok(Box::new(GSettingsProxy)),
        SystemProxyKind::Kde => Ok(Box::new(KdeProxy)),
        SystemProxyKind::Unsupported => Err(SystemProxyError::UnsupportedDesktop),
    }
}

pub struct NoopProxy;

impl SystemProxy for NoopProxy {
    fn apply(&self, _mode: &ProxyMode, _endpoints: &Endpoints) -> Result<(), SystemProxyError> {
        Ok(())
    }
    fn clear(&self) -> Result<(), SystemProxyError> {
        Ok(())
    }
}

fn parse_networksetup_state(out: &str) -> (bool, String, u16) {
    let mut enabled = false;
    let mut server = String::new();
    let mut port = 0u16;
    for line in out.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("Enabled:") {
            enabled = v.trim().eq_ignore_ascii_case("yes");
        } else if let Some(v) = line.strip_prefix("Server:") {
            server = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("Port:") {
            port = v.trim().parse().unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("URL:") {
            server = v.trim().to_string();
        }
    }
    (enabled, server, port)
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(any(target_os = "macos", test))]
fn apple_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(any(target_os = "macos", test))]
fn osascript_command(script: &str) -> String {
    format!(
        "do shell script {} with administrator privileges",
        apple_quote(script)
    )
}

pub fn macos_set_proxy_commands(
    service: &str,
    endpoints: &Endpoints,
    mode: ProxyMode,
) -> Vec<String> {
    match mode {
        ProxyMode::Global => vec![
            format!(
                "networksetup -setwebproxy {} 127.0.0.1 {} && networksetup -setwebproxystate {} on",
                sh_quote(service),
                endpoints.mixed.port(),
                sh_quote(service)
            ),
            format!(
                "networksetup -setsecurewebproxy {} 127.0.0.1 {} && networksetup -setsecurewebproxystate {} on",
                sh_quote(service),
                endpoints.mixed.port(),
                sh_quote(service)
            ),
            format!(
                "networksetup -setsocksfirewallproxy {} 127.0.0.1 {} && networksetup -setsocksfirewallproxystate {} on",
                sh_quote(service),
                endpoints.mixed.port(),
                sh_quote(service)
            ),
        ],
        ProxyMode::Pac => vec![format!(
            "networksetup -setautoproxyurl {} http://127.0.0.1:{}/proxy.pac && networksetup -setautoproxystate {} on",
            sh_quote(service),
            endpoints.pac.port(),
            sh_quote(service)
        )],
        ProxyMode::Manual | ProxyMode::Local => vec![],
    }
}

pub fn macos_clear_commands(service: &str) -> Vec<String> {
    vec![
        format!("networksetup -setwebproxystate {} off", sh_quote(service)),
        format!(
            "networksetup -setsecurewebproxystate {} off",
            sh_quote(service)
        ),
        format!(
            "networksetup -setsocksfirewallproxystate {} off",
            sh_quote(service)
        ),
        format!("networksetup -setautoproxystate {} off", sh_quote(service)),
    ]
}

pub fn macos_active_service() -> Option<String> {
    let iface = default_route_interface()?;
    let out = Command::new("networksetup")
        .arg("-listnetworkserviceorder")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    if let Some(name) = parse_service_order(&text, &iface) {
        return Some(name);
    }
    // 兜底：按常用名选择
    fallback_service()
}

fn parse_service_order(text: &str, iface: &str) -> Option<String> {
    let mut current: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('(') {
            if let Some(idx) = line.find(") ") {
                current = Some(line[idx + 2..].trim().to_string());
            }
        }
        if let Some(rest) = line.strip_prefix("(Hardware Port: ") {
            if let Some(inner) = rest.strip_suffix(')') {
                if let Some(eq) = inner.find("Device: ") {
                    let dev = inner[eq + "Device: ".len()..].trim();
                    if dev == iface {
                        return current.clone();
                    }
                }
            }
        }
    }
    None
}

fn default_route_interface() -> Option<String> {
    let out = Command::new("route")
        .args(["-n", "get", "default"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines().find_map(|l| {
        let l = l.trim();
        l.strip_prefix("interface: ").map(|s| s.to_string())
    })
}

fn fallback_service() -> Option<String> {
    let out = Command::new("networksetup")
        .arg("-listallnetworkservices")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut candidates = Vec::new();
    for line in text.lines().skip(1) {
        let line = line.trim().trim_start_matches('*').trim();
        if !line.is_empty() {
            candidates.push(line.to_string());
        }
    }
    for preferred in ["Wi-Fi", "Ethernet", "USB 10/100 LAN", "Thunderbolt Bridge"] {
        if candidates.iter().any(|c| c == preferred) {
            return Some(preferred.to_string());
        }
    }
    candidates.into_iter().next()
}

#[cfg(any(target_os = "macos", test))]
fn run_osascript(script: &str) -> Result<(), SystemProxyError> {
    let wrapped = osascript_command(script);
    let out = Command::new("osascript")
        .args(["-e", &wrapped])
        .output()
        .map_err(|e| SystemProxyError::CommandFailed(e.to_string()))?;
    if out.status.success() {
        tracing::info!("system proxy set via osascript");
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let detail = if detail.is_empty() {
            format!("exit code {}", out.status.code().unwrap_or(-1))
        } else {
            detail
        };
        Err(SystemProxyError::CommandFailed(format!(
            "osascript: {detail}"
        )))
    }
}

pub struct MacSystemProxy;

impl SystemProxy for MacSystemProxy {
    fn apply(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<(), SystemProxyError> {
        let service = macos_active_service().ok_or(SystemProxyError::UnsupportedDesktop)?;
        let cmds = macos_apply_commands(&service, endpoints, *mode);
        run_system_proxy(&cmds.join(" && "))
    }

    fn clear(&self) -> Result<(), SystemProxyError> {
        let service = macos_active_service().ok_or(SystemProxyError::UnsupportedDesktop)?;
        run_system_proxy(&macos_clear_commands(&service).join(" && "))
    }

    fn matches(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<bool, SystemProxyError> {
        let service = macos_active_service().ok_or(SystemProxyError::UnsupportedDesktop)?;
        let read = |arg: &str| -> Result<(bool, String, u16), SystemProxyError> {
            let out = Command::new("networksetup")
                .arg(arg)
                .arg(&service)
                .output()
                .map_err(|e| SystemProxyError::CommandFailed(e.to_string()))?;
            Ok(parse_networksetup_state(&String::from_utf8_lossy(
                &out.stdout,
            )))
        };
        match mode {
            ProxyMode::Global => {
                let (we, ws, wp) = read("-getwebproxy")?;
                let (se, ss, sp) = read("-getsecurewebproxy")?;
                let (xe, xs, xp) = read("-getsocksfirewallproxy")?;
                let want = format!("{}", endpoints.mixed.port());
                Ok(we
                    && ws == "127.0.0.1"
                    && wp.to_string() == want
                    && se
                    && ss == "127.0.0.1"
                    && sp.to_string() == want
                    && xe
                    && xs == "127.0.0.1"
                    && xp.to_string() == want)
            }
            ProxyMode::Pac => {
                let (e, url, _) = read("-getautoproxyurl")?;
                Ok(e && url == format!("http://127.0.0.1:{}/proxy.pac", endpoints.pac.port()))
            }
            ProxyMode::Manual | ProxyMode::Local => Ok(true),
        }
    }
}

/// 先清理全部代理项，再设置目标模式的代理，避免"手动代理+PAC"残留共存。
pub fn macos_apply_commands(service: &str, endpoints: &Endpoints, mode: ProxyMode) -> Vec<String> {
    let set = macos_set_proxy_commands(service, endpoints, mode);
    if set.is_empty() {
        return macos_clear_commands(service);
    }
    let mut all = macos_clear_commands(service);
    all.extend(set);
    all
}

#[cfg(target_os = "macos")]
fn run_system_proxy(script: &str) -> Result<(), SystemProxyError> {
    // 与 tanpopo 相同：直接执行 networksetup（实测无需管理员权限），失败再回退 osascript
    match run_direct(script) {
        Ok(()) => {
            tracing::info!("system proxy set via networksetup directly");
            Ok(())
        }
        Err(e) => {
            tracing::warn!("direct networksetup failed, falling back to osascript: {e}");
            run_osascript(script)
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn run_system_proxy(_script: &str) -> Result<(), SystemProxyError> {
    Err(SystemProxyError::UnsupportedDesktop)
}

#[cfg(target_os = "macos")]
fn run_direct(script: &str) -> Result<(), SystemProxyError> {
    let out = Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .output()
        .map_err(|e| SystemProxyError::CommandFailed(e.to_string()))?;
    if out.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(SystemProxyError::CommandFailed(format!(
            "networksetup: {detail}"
        )))
    }
}

pub fn gsettings_proxy_pairs(
    endpoints: &Endpoints,
    mode: ProxyMode,
) -> Vec<(String, String, String)> {
    let base = "org.gnome.system.proxy";
    match mode {
        ProxyMode::Global => vec![
            (
                format!("{base}.http"),
                "host".into(),
                endpoints.mixed.ip().to_string(),
            ),
            (
                format!("{base}.http"),
                "port".into(),
                endpoints.mixed.port().to_string(),
            ),
            (
                format!("{base}.https"),
                "host".into(),
                endpoints.mixed.ip().to_string(),
            ),
            (
                format!("{base}.https"),
                "port".into(),
                endpoints.mixed.port().to_string(),
            ),
            (
                format!("{base}.socks"),
                "host".into(),
                endpoints.mixed.ip().to_string(),
            ),
            (
                format!("{base}.socks"),
                "port".into(),
                endpoints.mixed.port().to_string(),
            ),
            (base.into(), "mode".into(), "manual".into()),
        ],
        ProxyMode::Pac => vec![
            (
                base.into(),
                "autoconfig-url".into(),
                format!("http://127.0.0.1:{}/proxy.pac", endpoints.pac.port()),
            ),
            (base.into(), "mode".into(), "auto".into()),
        ],
        ProxyMode::Manual | ProxyMode::Local => {
            vec![(base.into(), "mode".into(), "none".into())]
        }
    }
}

pub struct GSettingsProxy;

fn gsettings_set(schema: &str, key: &str, value: &str) -> Result<(), SystemProxyError> {
    let out = Command::new("gsettings")
        .args(["set", schema, key, value])
        .output()
        .map_err(|e| SystemProxyError::CommandFailed(e.to_string()))?;
    if out.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(SystemProxyError::CommandFailed(format!(
            "gsettings set {schema} {key}: {detail}"
        )))
    }
}

fn gsettings_get(schema: &str, key: &str) -> Result<String, SystemProxyError> {
    let out = Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .map_err(|e| SystemProxyError::CommandFailed(e.to_string()))?;
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(SystemProxyError::CommandFailed(format!(
            "gsettings get {schema} {key}: {detail}"
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .trim()
        .trim_matches('\'')
        .to_string())
}

impl SystemProxy for GSettingsProxy {
    fn apply(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<(), SystemProxyError> {
        // 先复位，再设置目标模式
        gsettings_set("org.gnome.system.proxy", "mode", "none")?;
        for (schema, key, value) in gsettings_proxy_pairs(endpoints, *mode) {
            gsettings_set(&schema, &key, &value)?;
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), SystemProxyError> {
        gsettings_set("org.gnome.system.proxy", "mode", "none")
    }

    fn matches(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<bool, SystemProxyError> {
        let base = "org.gnome.system.proxy";
        let current_mode = gsettings_get(base, "mode")?;
        match mode {
            ProxyMode::Global => {
                if current_mode != "manual" {
                    return Ok(false);
                }
                for protocol in ["http", "https", "socks"] {
                    let schema = format!("{base}.{protocol}");
                    if gsettings_get(&schema, "host")? != endpoints.mixed.ip().to_string()
                        || gsettings_get(&schema, "port")? != endpoints.mixed.port().to_string()
                    {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            ProxyMode::Pac => Ok(current_mode == "auto"
                && gsettings_get(base, "autoconfig-url")?
                    == format!("http://127.0.0.1:{}/proxy.pac", endpoints.pac.port())),
            ProxyMode::Manual | ProxyMode::Local => Ok(current_mode == "none"),
        }
    }
}

pub fn kde_proxy_pairs(endpoints: &Endpoints, mode: ProxyMode) -> Vec<(String, String)> {
    match mode {
        ProxyMode::Global => vec![
            ("ProxyType".into(), "1".into()),
            (
                "httpProxy".into(),
                format!("http://127.0.0.1:{}", endpoints.mixed.port()),
            ),
        ],
        ProxyMode::Pac => vec![
            ("ProxyType".into(), "2".into()),
            (
                "Proxy Config Script".into(),
                format!("http://127.0.0.1:{}/proxy.pac", endpoints.pac.port()),
            ),
        ],
        ProxyMode::Manual | ProxyMode::Local => vec![("ProxyType".into(), "0".into())],
    }
}

pub struct KdeProxy;

impl SystemProxy for KdeProxy {
    fn apply(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<(), SystemProxyError> {
        // 先复位，再设置目标模式
        let _ = Command::new("kwriteconfig6")
            .args([
                "--file",
                "kioslaverc",
                "--group",
                "Proxy Settings",
                "--key",
                "ProxyType",
                "0",
            ])
            .status();
        for (key, value) in kde_proxy_pairs(endpoints, *mode) {
            let _ = Command::new("kwriteconfig6")
                .args([
                    "--file",
                    "kioslaverc",
                    "--group",
                    "Proxy Settings",
                    "--key",
                    &key,
                    &value,
                ])
                .status();
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), SystemProxyError> {
        let _ = Command::new("kwriteconfig6")
            .args([
                "--file",
                "kioslaverc",
                "--group",
                "Proxy Settings",
                "--key",
                "ProxyType",
                "0",
            ])
            .status();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osascript_uses_apple_double_quotes() {
        let cmd = osascript_command("networksetup -setwebproxy 'Wi-Fi' 127.0.0.1 1080");
        assert_eq!(
            cmd,
            "do shell script \"networksetup -setwebproxy 'Wi-Fi' 127.0.0.1 1080\" with administrator privileges"
        );
    }

    #[test]
    fn osascript_escapes_inner_quotes() {
        let cmd = osascript_command("echo \"a\"");
        assert!(cmd.contains("echo \\\"a\\\""));
    }

    fn endpoints() -> Endpoints {
        Endpoints {
            mixed: "127.0.0.1:1080".parse().unwrap(),
            pac: "127.0.0.1:8090".parse().unwrap(),
        }
    }

    #[test]
    fn macos_global_commands() {
        let cmds = macos_set_proxy_commands("Wi-Fi", &endpoints(), ProxyMode::Global);
        let joined = cmds.join(" && ");
        assert!(joined.contains("-setwebproxy"));
        assert!(joined.contains("-setsocksfirewallproxy"));
        assert!(joined.contains("1080"));
    }

    #[test]
    fn macos_pac_commands() {
        let cmds = macos_set_proxy_commands("Wi-Fi", &endpoints(), ProxyMode::Pac);
        let joined = cmds.join(" && ");
        assert!(joined.contains("-setautoproxyurl"));
        assert!(joined.contains("8090"));
    }

    #[test]
    fn gsettings_global_pairs() {
        let pairs = gsettings_proxy_pairs(&endpoints(), ProxyMode::Global);
        assert!(pairs.iter().any(|(schema, key, value)| {
            schema == "org.gnome.system.proxy" && key == "mode" && value == "manual"
        }));
        assert!(pairs.iter().any(|(schema, key, value)| {
            schema == "org.gnome.system.proxy.http" && key == "port" && value == "1080"
        }));
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn detects_ubuntu_gnome_desktop() {
        assert_eq!(detect_desktop("ubuntu:GNOME"), SystemProxyKind::GSettings);
        assert_eq!(detect_desktop("GNOME"), SystemProxyKind::GSettings);
        assert_eq!(detect_desktop("KDE:Plasma"), SystemProxyKind::Kde);
    }

    #[test]
    fn noop_proxy_is_noop() {
        let p = NoopProxy;
        assert!(p.apply(&ProxyMode::Global, &endpoints()).is_ok());
        assert!(p.clear().is_ok());
    }

    #[test]
    fn parse_service_order_matches_default_route() {
        let text = "(1) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en0)\n\n(2) USB 10/100/1G/2.5G LAN\n(Hardware Port: USB 10/100/1G/2.5G LAN, Device: en7)\n";
        assert_eq!(
            parse_service_order(text, "en7").as_deref(),
            Some("USB 10/100/1G/2.5G LAN")
        );
        assert_eq!(parse_service_order(text, "en0").as_deref(), Some("Wi-Fi"));
        assert_eq!(parse_service_order(text, "en99"), None);
    }

    #[test]
    fn macos_apply_clears_before_setting() {
        let cmds = macos_apply_commands("Wi-Fi", &endpoints(), ProxyMode::Global);
        let joined = cmds.join(" && ");
        let clear_idx = joined.find("-setwebproxystate 'Wi-Fi' off").unwrap();
        let set_idx = joined.find("-setwebproxy 'Wi-Fi' 127.0.0.1 1080").unwrap();
        assert!(clear_idx < set_idx);
    }

    #[test]
    fn macos_manual_apply_only_clears() {
        let cmds = macos_apply_commands("Wi-Fi", &endpoints(), ProxyMode::Manual);
        assert_eq!(cmds, macos_clear_commands("Wi-Fi"));
    }

    #[test]
    fn parses_networksetup_state() {
        let out = "Enabled: Yes\nServer: 127.0.0.1\nPort: 1087\nAuthenticated Proxy Enabled: 0\n";
        assert_eq!(
            parse_networksetup_state(out),
            (true, "127.0.0.1".into(), 1087)
        );
        let pac = "URL: http://127.0.0.1:8090/proxy.pac\nEnabled: Yes\n";
        assert_eq!(
            parse_networksetup_state(pac),
            (true, "http://127.0.0.1:8090/proxy.pac".into(), 0)
        );
        assert_eq!(
            parse_networksetup_state("Enabled: No\n"),
            (false, String::new(), 0)
        );
    }
}
