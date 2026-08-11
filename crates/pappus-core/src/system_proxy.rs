use crate::config::model::ProxyMode;
use std::net::SocketAddr;
use std::process::Command;
use thiserror::Error;

#[cfg(target_os = "macos")]
mod mac_privileged {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int, c_void};
    use std::sync::{Mutex, OnceLock};

    const K_AUTH_FLAG_DEFAULTS: u32 = 0;
    const K_AUTH_FLAG_EXTEND_RIGHTS: u32 = 1 << 1;
    const K_AUTH_FLAG_INTERACTION_ALLOWED: u32 = 1 << 2;

    #[repr(C)]
    struct AuthorizationOpaqueRef {
        _private: [u8; 0],
    }
    type AuthorizationRef = *mut AuthorizationOpaqueRef;

    #[link(name = "Security", kind = "framework")]
    extern "C" {
        fn AuthorizationCreate(
            rights: *const c_void,
            options: *const c_void,
            flags: u32,
            authorization: *mut AuthorizationRef,
        ) -> c_int;
        fn AuthorizationExecuteWithPrivileges(
            authorization: AuthorizationRef,
            path_to_tool: *const c_char,
            options: u32,
            arguments: *const *const c_char,
            communications_pipe: *mut c_void,
        ) -> c_int;
    }

    struct AuthRef {
        ptr: AuthorizationRef,
        rights_granted: bool,
    }
    // 仅在进程内串行使用，不跨线程共享
    unsafe impl Send for AuthRef {}
    unsafe impl Sync for AuthRef {}

    static AUTH: OnceLock<Mutex<Option<AuthRef>>> = OnceLock::new();

    fn auth() -> &'static Mutex<Option<AuthRef>> {
        AUTH.get_or_init(|| Mutex::new(None))
    }

    /// 以管理员权限执行 shell 脚本；首次会弹授权框，之后复用会话授权不再弹。
    pub fn run_script(script: &str) -> Result<(), String> {
        let mut guard = auth().lock().map_err(|e| e.to_string())?;
        if guard.is_none() {
            let mut ptr = std::ptr::null_mut();
            let status = unsafe {
                AuthorizationCreate(
                    std::ptr::null(),
                    std::ptr::null(),
                    K_AUTH_FLAG_DEFAULTS,
                    &mut ptr,
                )
            };
            if status != 0 {
                return Err(format!("AuthorizationCreate failed: {status}"));
            }
            *guard = Some(AuthRef {
                ptr,
                rights_granted: false,
            });
        }
        let auth_ref = guard.as_ref().unwrap();
        let flags = if auth_ref.rights_granted {
            K_AUTH_FLAG_DEFAULTS
        } else {
            K_AUTH_FLAG_EXTEND_RIGHTS | K_AUTH_FLAG_INTERACTION_ALLOWED
        };
        let sh = CString::new("/bin/sh").map_err(|e| e.to_string())?;
        let flag = CString::new("-c").map_err(|e| e.to_string())?;
        let script_c = CString::new(script).map_err(|e| e.to_string())?;
        let args = [
            sh.as_ptr(),
            flag.as_ptr(),
            script_c.as_ptr(),
            std::ptr::null(),
        ];
        let status = unsafe {
            AuthorizationExecuteWithPrivileges(
                auth_ref.ptr,
                sh.as_ptr(),
                flags,
                args.as_ptr(),
                std::ptr::null_mut(),
            )
        };
        if status != 0 {
            return Err(format!(
                "AuthorizationExecuteWithPrivileges failed: {status}"
            ));
        }
        if let Some(a) = guard.as_mut() {
            a.rights_granted = true;
        }
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum SystemProxyError {
    #[error("permission denied (macOS 需要管理员授权以设置系统代理)")]
    PermissionDenied,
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
}

pub fn detect() -> SystemProxyKind {
    #[cfg(target_os = "macos")]
    {
        SystemProxyKind::MacOS
    }
    #[cfg(not(target_os = "macos"))]
    {
        match std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .as_str()
        {
            "GNOME" => SystemProxyKind::GSettings,
            s if s.to_ascii_lowercase().contains("kde") => SystemProxyKind::Kde,
            _ => SystemProxyKind::Unsupported,
        }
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
        let cmds = macos_set_proxy_commands(&service, endpoints, *mode);
        if cmds.is_empty() {
            return Ok(());
        }
        tracing::info!("requesting admin authorization to set macOS system proxy");
        run_privileged_or_osascript(&cmds.join(" && "))
    }

    fn clear(&self) -> Result<(), SystemProxyError> {
        let service = macos_active_service().ok_or(SystemProxyError::UnsupportedDesktop)?;
        tracing::info!("requesting admin authorization to clear macOS system proxy");
        run_privileged_or_osascript(&macos_clear_commands(&service).join(" && "))
    }
}

#[cfg(target_os = "macos")]
fn run_privileged_or_osascript(script: &str) -> Result<(), SystemProxyError> {
    // osascript 弹授权框对未签名应用最可靠；特权执行（会话级缓存）作为兜底
    match run_osascript(script) {
        Ok(()) => Ok(()),
        Err(e) => {
            tracing::warn!("osascript failed, trying privileged execution: {e}");
            mac_privileged::run_script(script)
                .map_err(|e| SystemProxyError::CommandFailed(format!("privileged exec: {e}")))
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn run_privileged_or_osascript(_script: &str) -> Result<(), SystemProxyError> {
    Err(SystemProxyError::UnsupportedDesktop)
}

pub fn gsettings_proxy_pairs(endpoints: &Endpoints, mode: ProxyMode) -> Vec<(String, String)> {
    match mode {
        ProxyMode::Global => vec![
            ("mode".into(), "manual".into()),
            (
                "http".into(),
                format!("http://127.0.0.1:{}", endpoints.mixed.port()),
            ),
            (
                "https".into(),
                format!("http://127.0.0.1:{}", endpoints.mixed.port()),
            ),
            (
                "socks".into(),
                format!("socks://127.0.0.1:{}", endpoints.mixed.port()),
            ),
        ],
        ProxyMode::Pac => vec![
            ("mode".into(), "auto".into()),
            (
                "autoconfig-url".into(),
                format!("http://127.0.0.1:{}/proxy.pac", endpoints.pac.port()),
            ),
        ],
        ProxyMode::Manual | ProxyMode::Local => vec![("mode".into(), "none".into())],
    }
}

pub struct GSettingsProxy;

impl SystemProxy for GSettingsProxy {
    fn apply(&self, mode: &ProxyMode, endpoints: &Endpoints) -> Result<(), SystemProxyError> {
        for (key, value) in gsettings_proxy_pairs(endpoints, *mode) {
            let schema = match key.as_str() {
                "http" => "org.gnome.system.proxy.http",
                "https" => "org.gnome.system.proxy.https",
                "socks" => "org.gnome.system.proxy.socks",
                _ => "org.gnome.system.proxy",
            };
            let _ = Command::new("gsettings")
                .args(["set", schema, &key, &value])
                .status();
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), SystemProxyError> {
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.system.proxy", "mode", "none"])
            .status();
        Ok(())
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
        assert!(pairs.contains(&("mode".to_string(), "manual".to_string())));
        assert!(pairs.iter().any(|(k, v)| k == "http" && v.contains("1080")));
    }

    #[test]
    fn noop_proxy_is_noop() {
        let p = NoopProxy;
        assert!(p.apply(&ProxyMode::Global, &endpoints()).is_ok());
        assert!(p.clear().is_ok());
    }
}
