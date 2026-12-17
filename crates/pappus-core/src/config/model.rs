use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyMode {
    Local,
    Global,
    Pac,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxySettings {
    pub mixed_port: u16,
    pub pac_port: u16,
    pub listen: String,
    pub udp: bool,
}

impl Default for ProxySettings {
    fn default() -> Self {
        Self {
            mixed_port: 1080,
            pac_port: 8090,
            listen: "127.0.0.1".to_string(),
            udp: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerType {
    #[default]
    Trojan,
    Shadowsocks,
    Vless,
    Vmess,
    Hysteria2,
    Tuic,
    WireGuard,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    #[serde(rename = "type")]
    pub type_: ServerType,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub password: String,
    pub cipher: Option<String>,
    pub sni: Option<String>,
    pub udp: bool,
    #[serde(default)]
    pub insecure: bool,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub alter_id: Option<u16>,
    #[serde(default)]
    pub security: Option<String>,
    #[serde(default)]
    pub network: Option<String>,
    #[serde(default)]
    pub ws_path: Option<String>,
    #[serde(default)]
    pub ws_host: Option<String>,
    #[serde(default)]
    pub grpc_service_name: Option<String>,
    #[serde(default)]
    pub flow: Option<String>,
    #[serde(default)]
    pub reality_public_key: Option<String>,
    #[serde(default)]
    pub reality_short_id: Option<String>,
    #[serde(default)]
    pub obfs: Option<String>,
    #[serde(default)]
    pub obfs_password: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alpn: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub name: String,
    pub url: String,
    pub nodes: Vec<Server>,
    pub updated_at: Option<String>,
    #[serde(default)]
    pub skipped: usize,
    #[serde(default)]
    pub usage: Option<Usage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub used: u64,
    pub total: Option<u64>,
    pub expire: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PacSettings {
    pub use_gfwlist: bool,
    pub custom_rules: Vec<String>,
}

impl Default for PacSettings {
    fn default() -> Self {
        Self {
            use_gfwlist: true,
            custom_rules: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogSettings {
    pub level: String,
    #[serde(default = "default_log_format")]
    pub format: String,
    pub max_size_mb: u64,
    pub max_files: u32,
}

impl Default for LogSettings {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            format: default_log_format(),
            max_size_mb: 10,
            max_files: 5,
        }
    }
}

fn default_log_format() -> String {
    "text".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    pub version: u32,
    pub mode: ProxyMode,
    pub proxy: ProxySettings,
    pub selected_server: Option<String>,
    pub servers: Vec<Server>,
    pub subscriptions: Vec<Subscription>,
    pub pac: PacSettings,
    pub logs: LogSettings,
    pub theme: Theme,
    #[serde(default = "default_auto_refresh_hours")]
    pub subscriptions_auto_refresh_hours: u32,
    pub singbox_bin: Option<String>,
    pub i18n: String,
}

fn default_auto_refresh_hours() -> u32 {
    12
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            mode: ProxyMode::Local,
            proxy: ProxySettings::default(),
            selected_server: None,
            servers: Vec::new(),
            subscriptions: Vec::new(),
            pac: PacSettings::default(),
            logs: LogSettings::default(),
            theme: Theme::System,
            subscriptions_auto_refresh_hours: default_auto_refresh_hours(),
            singbox_bin: None,
            i18n: "zh-CN".to_string(),
        }
    }
}

impl AppConfig {
    pub fn all_servers(&self) -> impl Iterator<Item = &Server> {
        self.servers
            .iter()
            .chain(self.subscriptions.iter().flat_map(|s| &s.nodes))
    }

    pub fn clear_missing_selection(&mut self) {
        if crate::server::selected_server(self).is_none() {
            self.selected_server = None;
        }
    }
}
