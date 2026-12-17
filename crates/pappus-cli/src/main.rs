use clap::{Parser, Subcommand, ValueEnum};
use pappus_core::backend::binary::{kernel_info, resolve_singbox_bin};
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::model::{ProxyMode, Server, ServerType, Subscription};
use pappus_core::config::store::ConfigStore;
use pappus_core::config::{config_dir, config_path, lock_path};
use pappus_core::diagnose::{build_report, fill_server_latency};
use pappus_core::logging::init_logging;
use pappus_core::qrcode::{decode_qrcode_png, generate_qrcode_png};
use pappus_core::runtime::{endpoints_from_cfg, ProxyRuntime};
use pappus_core::server::{add_server, remove_server, update_server};
use pappus_core::subscription::{apply_feed, fetch_feed, subscription_url};
use pappus_core::system_proxy::{
    default_proxy, detect, gsettings_proxy_pairs, kde_proxy_pairs, macos_active_service,
    macos_clear_commands, macos_set_proxy_commands, Endpoints, NoopProxy, SystemProxy,
    SystemProxyKind,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::watch;
use uuid::Uuid;

#[derive(Parser)]
#[command(
    name = "pappus",
    version,
    about = "Lightweight Trojan/Shadowsocks proxy client"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Run {
        #[arg(long)]
        singbox_bin: Option<PathBuf>,
    },
    Servers {
        #[command(subcommand)]
        cmd: Box<ServersCmd>,
    },
    Mode {
        #[command(subcommand)]
        cmd: ModeCmd,
    },
    Config {
        #[command(subcommand)]
        cmd: ConfigCmd,
    },
    Status {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    Diagnose {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    Proxy {
        #[command(subcommand)]
        cmd: ProxyCmd,
    },
    Subscription {
        #[command(subcommand)]
        cmd: SubscriptionCmd,
    },
    Qr {
        #[command(subcommand)]
        cmd: QrCmd,
    },
}

#[derive(Subcommand)]
enum ServersCmd {
    Add {
        #[arg(value_enum)]
        type_: TypeArg,
        name: String,
        host: String,
        port: u16,
        password: Option<String>,
        #[arg(long)]
        cipher: Option<String>,
        #[arg(long)]
        sni: Option<String>,
        #[arg(long, default_value_t = true)]
        udp: bool,
        #[arg(long, default_value_t = false)]
        insecure: bool,
        #[arg(long)]
        uuid: Option<String>,
        #[arg(long)]
        alter_id: Option<u16>,
        #[arg(long)]
        security: Option<String>,
        #[arg(long)]
        network: Option<String>,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        ws_host: Option<String>,
        #[arg(long)]
        grpc_service_name: Option<String>,
        #[arg(long)]
        flow: Option<String>,
        #[arg(long)]
        pbk: Option<String>,
        #[arg(long)]
        sid: Option<String>,
        #[arg(long)]
        obfs: Option<String>,
        #[arg(long)]
        obfs_password: Option<String>,
    },
    List {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    Remove {
        id: String,
    },
    Select {
        id: String,
    },
    Update {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        password: Option<String>,
        #[arg(long)]
        cipher: Option<String>,
        #[arg(long)]
        sni: Option<String>,
        #[arg(long)]
        udp: Option<bool>,
        #[arg(long)]
        insecure: Option<bool>,
        #[arg(long)]
        uuid: Option<String>,
        #[arg(long)]
        alter_id: Option<u16>,
        #[arg(long)]
        security: Option<String>,
        #[arg(long)]
        network: Option<String>,
        #[arg(long)]
        path: Option<String>,
        #[arg(long)]
        ws_host: Option<String>,
        #[arg(long)]
        grpc_service_name: Option<String>,
        #[arg(long)]
        flow: Option<String>,
        #[arg(long)]
        pbk: Option<String>,
        #[arg(long)]
        sid: Option<String>,
        #[arg(long)]
        obfs: Option<String>,
        #[arg(long)]
        obfs_password: Option<String>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum TypeArg {
    Trojan,
    Shadowsocks,
    Vless,
    Vmess,
    Hysteria2,
}

impl From<TypeArg> for ServerType {
    fn from(t: TypeArg) -> Self {
        match t {
            TypeArg::Trojan => ServerType::Trojan,
            TypeArg::Shadowsocks => ServerType::Shadowsocks,
            TypeArg::Vless => ServerType::Vless,
            TypeArg::Vmess => ServerType::Vmess,
            TypeArg::Hysteria2 => ServerType::Hysteria2,
        }
    }
}

#[derive(Subcommand)]
enum ModeCmd {
    Set { mode: ModeArg },
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Local,
    Global,
    Pac,
    Manual,
}

impl From<ModeArg> for ProxyMode {
    fn from(m: ModeArg) -> Self {
        match m {
            ModeArg::Local => ProxyMode::Local,
            ModeArg::Global => ProxyMode::Global,
            ModeArg::Pac => ProxyMode::Pac,
            ModeArg::Manual => ProxyMode::Manual,
        }
    }
}

#[derive(Subcommand)]
enum ConfigCmd {
    Validate,
}

#[derive(Subcommand)]
enum ProxyCmd {
    Apply {
        #[arg(long)]
        mode: Option<ModeArg>,
        #[arg(long, default_value_t = false)]
        dry_run: bool,
    },
    Clear {
        #[arg(long, default_value_t = false)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum SubscriptionCmd {
    Add {
        name: String,
        url: String,
    },
    List {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    Refresh {
        id: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    Remove {
        id: String,
    },
}

#[derive(Subcommand)]
enum QrCmd {
    Generate {
        id: String,
        #[arg(long)]
        output: PathBuf,
    },
    Decode {
        path: PathBuf,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
}

#[derive(Serialize)]
struct CliResult {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

fn ok(data: Value) -> CliResult {
    CliResult {
        ok: true,
        data: Some(data),
        code: None,
        message: None,
    }
}

fn fail(code: &str, message: String) -> CliResult {
    CliResult {
        ok: false,
        data: None,
        code: Some(code.to_string()),
        message: Some(message),
    }
}

fn print_result(r: CliResult) {
    println!("{}", serde_json::to_string_pretty(&r).unwrap());
    if !r.ok {
        std::process::exit(1);
    }
}

fn load() -> Result<
    (ConfigStore, pappus_core::config::model::AppConfig),
    pappus_core::config::store::ConfigError,
> {
    let store = ConfigStore::new(config_path());
    let cfg = store.load()?;
    Ok((store, cfg))
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Commands::Status { json } => {
            let _ = json;
            status_cmd()
        }
        Commands::Mode {
            cmd: ModeCmd::Set { mode },
        } => mode_cmd(mode.into()),
        Commands::Config {
            cmd: ConfigCmd::Validate,
        } => validate_cmd(),
        Commands::Servers { cmd } => servers_cmd(*cmd),
        Commands::Run { singbox_bin } => run_cmd(singbox_bin),
        Commands::Diagnose { json } => diagnose_cmd(json),
        Commands::Proxy { cmd } => proxy_cmd(cmd),
        Commands::Subscription { cmd } => subscription_cmd(cmd),
        Commands::Qr { cmd } => qr_cmd(cmd),
    };
    print_result(result);
}

fn status_cmd() -> CliResult {
    let (_, cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    let running = {
        let mut m = CoreManager::new();
        m.acquire_lock(&lock_path()).is_err()
    };
    let kernel = resolve_singbox_bin(
        cfg.singbox_bin.clone().map(PathBuf::from),
        bundled_bin_path(),
    )
    .and_then(|bin| kernel_info(&bin, "bundled"))
    .ok()
    .map(|k| json!({ "version": k.version, "arch": k.arch, "source": k.source }));
    ok(json!({
        "running": running,
        "mode": cfg.mode,
        "selected_server": cfg.selected_server,
        "kernel": kernel,
    }))
}

fn diagnose_cmd(json: bool) -> CliResult {
    let (_, cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    let proxy: Box<dyn SystemProxy> = match default_proxy() {
        Ok(p) => p,
        Err(_) => Box::new(NoopProxy),
    };
    let bin = resolve_singbox_bin(
        cfg.singbox_bin.clone().map(PathBuf::from),
        bundled_bin_path(),
    )
    .ok();
    let log_path = config_dir().join("logs/pappus.log");
    let mut report = {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(build_report(&cfg, None, bin.as_deref(), &*proxy, &log_path))
    };
    let mut m = CoreManager::new();
    report.kernel.running = m.acquire_lock(&lock_path()).is_err();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(fill_server_latency(&mut report, Duration::from_secs(3)));

    if json {
        return ok(serde_json::to_value(&report).unwrap_or(Value::Null));
    }
    let latency = report
        .server
        .as_ref()
        .and_then(|s| s.latency_ms)
        .map(|ms| format!("{ms}ms"))
        .unwrap_or_else(|| "n/a".into());
    let summary = format!(
        "mode={}\nkernel_running={}\nsystem_proxy_consistent={}\nserver_latency={}\nrecent_errors={}\ntraffic=up:{}B down:{}B",
        report.config.mode,
        report.kernel.running,
        report
            .system_proxy
            .consistent
            .map(|b| b.to_string())
            .unwrap_or_else(|| "unknown".into()),
        latency,
        report.recent_errors.len(),
        report.traffic.up,
        report.traffic.down,
    );
    ok(json!({ "summary": summary }))
}

fn bundled_bin_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [
        dir.join("resources/sing-box/sing-box"),
        dir.join("sing-box"),
        dir.join("../Resources/sing-box"),
    ]
    .into_iter()
    .find(|c| c.exists())
}

fn mode_cmd(mode: ProxyMode) -> CliResult {
    let (store, mut cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    cfg.mode = mode;
    if let Err(e) = store.save(&cfg) {
        return fail("config", e.to_string());
    }
    ok(json!({ "mode": cfg.mode }))
}

fn validate_cmd() -> CliResult {
    match load() {
        Ok((_, cfg)) => ok(json!({ "valid": true, "servers": cfg.all_servers().count() })),
        Err(e) => fail("config", e.to_string()),
    }
}

fn servers_cmd(cmd: ServersCmd) -> CliResult {
    let (store, mut cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    match cmd {
        ServersCmd::Add {
            type_,
            name,
            host,
            port,
            password,
            cipher,
            sni,
            udp,
            insecure,
            uuid,
            alter_id,
            security,
            network,
            path,
            ws_host,
            grpc_service_name,
            flow,
            pbk,
            sid,
            obfs,
            obfs_password,
        } => {
            let server = Server {
                id: String::new(),
                type_: type_.into(),
                name,
                host,
                port,
                password: password.unwrap_or_default(),
                cipher,
                sni,
                udp,
                insecure,
                uuid,
                alter_id,
                security,
                network,
                ws_path: path,
                ws_host,
                grpc_service_name,
                flow,
                reality_public_key: pbk,
                reality_short_id: sid,
                obfs,
                obfs_password,
                ..Default::default()
            };
            match add_server(&mut cfg, server) {
                Ok(s) => {
                    if let Err(e) = store.save(&cfg) {
                        return fail("config", e.to_string());
                    }
                    ok(json!({ "id": s.id, "name": s.name }))
                }
                Err(e) => fail("server", e.to_string()),
            }
        }
        ServersCmd::List { json } => {
            let _ = json;
            let servers: Vec<Value> = cfg
                .all_servers()
                .map(|s| {
                    json!({
                        "id": s.id,
                        "type": s.type_,
                        "name": s.name,
                        "host": s.host,
                        "port": s.port,
                    })
                })
                .collect();
            ok(json!({ "servers": servers }))
        }
        ServersCmd::Select { id } => {
            if let Err(e) = pappus_core::server::select_server(&mut cfg, &id) {
                return fail("server", e.to_string());
            }
            if let Err(e) = store.save(&cfg) {
                return fail("config", e.to_string());
            }
            ok(json!({"selected": id}))
        }
        ServersCmd::Remove { id } => match remove_server(&mut cfg, &id) {
            Ok(()) => {
                if let Err(e) = store.save(&cfg) {
                    return fail("config", e.to_string());
                }
                ok(json!({ "removed": id }))
            }
            Err(e) => fail("server", e.to_string()),
        },
        ServersCmd::Update {
            id,
            name,
            host,
            port,
            password,
            cipher,
            sni,
            udp,
            insecure,
            uuid,
            alter_id,
            security,
            network,
            path,
            ws_host,
            grpc_service_name,
            flow,
            pbk,
            sid,
            obfs,
            obfs_password,
        } => {
            let idx = match cfg.servers.iter().position(|s| s.id == id) {
                Some(i) => i,
                None => return fail("server", format!("server not found: {id}")),
            };
            let mut s = cfg.servers[idx].clone();
            if let Some(v) = name {
                s.name = v;
            }
            if let Some(v) = host {
                s.host = v;
            }
            if let Some(v) = port {
                s.port = v;
            }
            if let Some(v) = password {
                s.password = v;
            }
            if let Some(v) = cipher {
                s.cipher = Some(v);
            }
            if let Some(v) = sni {
                s.sni = Some(v);
            }
            if let Some(v) = udp {
                s.udp = v;
            }
            if let Some(v) = insecure {
                s.insecure = v;
            }
            if let Some(v) = uuid {
                s.uuid = Some(v);
            }
            if let Some(v) = alter_id {
                s.alter_id = Some(v);
            }
            if let Some(v) = security {
                s.security = Some(v);
            }
            if let Some(v) = network {
                s.network = Some(v);
            }
            if let Some(v) = path {
                s.ws_path = Some(v);
            }
            if let Some(v) = ws_host {
                s.ws_host = Some(v);
            }
            if let Some(v) = grpc_service_name {
                s.grpc_service_name = Some(v);
            }
            if let Some(v) = flow {
                s.flow = Some(v);
            }
            if let Some(v) = pbk {
                s.reality_public_key = Some(v);
            }
            if let Some(v) = sid {
                s.reality_short_id = Some(v);
            }
            if let Some(v) = obfs {
                s.obfs = Some(v);
            }
            if let Some(v) = obfs_password {
                s.obfs_password = Some(v);
            }
            match update_server(&mut cfg, s) {
                Ok(()) => {
                    if let Err(e) = store.save(&cfg) {
                        return fail("config", e.to_string());
                    }
                    ok(json!({ "updated": id }))
                }
                Err(e) => fail("server", e.to_string()),
            }
        }
    }
}

fn run_cmd(singbox_bin: Option<PathBuf>) -> CliResult {
    let (_, cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    if cfg.mode == ProxyMode::Local {
        return fail(
            "backend",
            "本地模式为直连，无需运行代理；请切换到 仅本地端口 / PAC / 全局".into(),
        );
    }
    let _log_handle = init_logging(&cfg.logs, &config_dir().join("logs"));
    let bin = match resolve_singbox_bin(
        singbox_bin.or_else(|| cfg.singbox_bin.clone().map(PathBuf::from)),
        bundled_bin_path(),
    ) {
        Ok(b) => b,
        Err(e) => return fail("backend", e.to_string()),
    };
    let proxy = match default_proxy() {
        Ok(p) => p,
        Err(e) => return fail("unsupported-desktop", e.to_string()),
    };
    let mut rt = ProxyRuntime::new(cfg, proxy);
    if let Some(path) = gfwlist_path() {
        rt = rt.with_gfwlist(path);
    }
    if let Err(e) = rt.manager.acquire_lock(&lock_path()) {
        return fail("lock", format!("another instance is running: {e}"));
    }
    rt.manager.cleanup_stale_kernels();
    let (tx, rx) = watch::channel(false);
    let async_rt = tokio::runtime::Runtime::new().unwrap();
    async_rt.block_on(async move {
        let mut rt = rt;
        let supervise = rt.run_supervised(&bin, rx);
        tokio::pin!(supervise);
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                let _ = tx.send(true);
                let _ = (&mut supervise).await;
            }
            res = &mut supervise => {
                if let Err(e) = res {
                    return fail("backend", e.to_string());
                }
            }
        }
        ok(json!({ "stopped": true }))
    })
}

fn gfwlist_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("PAPPUS_GFWLIST") {
        return Some(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("resources/gfwlist.txt");
            if p.exists() {
                return Some(p);
            }
        }
    }
    let p = PathBuf::from("resources/gfwlist.txt");
    p.exists().then_some(p)
}

fn dry_run_commands(mode: &ProxyMode, endpoints: &Endpoints) -> Result<Vec<String>, String> {
    match detect() {
        SystemProxyKind::MacOS => {
            let service = macos_active_service().unwrap_or_else(|| "Wi-Fi".into());
            Ok(macos_set_proxy_commands(&service, endpoints, *mode))
        }
        SystemProxyKind::GSettings => Ok(gsettings_proxy_pairs(endpoints, *mode)
            .into_iter()
            .map(|(_, k, v)| format!("{k}={v}"))
            .collect()),
        SystemProxyKind::Kde => Ok(kde_proxy_pairs(endpoints, *mode)
            .into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect()),
        SystemProxyKind::Unsupported => Err("unsupported desktop environment".into()),
    }
}

fn dry_run_clear_commands() -> Result<Vec<String>, String> {
    match detect() {
        SystemProxyKind::MacOS => {
            let service = macos_active_service().unwrap_or_else(|| "Wi-Fi".into());
            Ok(macos_clear_commands(&service))
        }
        SystemProxyKind::GSettings => Ok(vec!["mode=none".into()]),
        SystemProxyKind::Kde => Ok(vec!["ProxyType=0".into()]),
        SystemProxyKind::Unsupported => Err("unsupported desktop environment".into()),
    }
}

fn proxy_cmd(cmd: ProxyCmd) -> CliResult {
    let (_, cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    match cmd {
        ProxyCmd::Apply { mode, dry_run } => {
            let mode = mode.map(|m| m.into()).unwrap_or(cfg.mode);
            let endpoints = match endpoints_from_cfg(&cfg) {
                Ok(e) => e,
                Err(e) => return fail("runtime", e.to_string()),
            };
            if dry_run {
                return match dry_run_commands(&mode, &endpoints) {
                    Ok(commands) => ok(json!({ "mode": mode, "commands": commands })),
                    Err(e) => fail("unsupported-desktop", e),
                };
            }
            let proxy = match default_proxy() {
                Ok(p) => p,
                Err(e) => return fail("unsupported-desktop", e.to_string()),
            };
            match proxy.apply(&mode, &endpoints) {
                Ok(()) => ok(json!({ "applied": mode })),
                Err(e) => fail("proxy", e.to_string()),
            }
        }
        ProxyCmd::Clear { dry_run } => {
            if dry_run {
                return match dry_run_clear_commands() {
                    Ok(commands) => ok(json!({ "commands": commands })),
                    Err(e) => fail("unsupported-desktop", e),
                };
            }
            let proxy = match default_proxy() {
                Ok(p) => p,
                Err(e) => return fail("unsupported-desktop", e.to_string()),
            };
            match proxy.clear() {
                Ok(()) => ok(json!({ "cleared": true })),
                Err(e) => fail("proxy", e.to_string()),
            }
        }
    }
}

fn subscription_cmd(cmd: SubscriptionCmd) -> CliResult {
    let (store, mut cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    match cmd {
        SubscriptionCmd::Add { name, url } => {
            if let Err(e) = subscription_url(&url) {
                return fail("subscription", e.to_string());
            }
            let sub = Subscription {
                id: Uuid::new_v4().to_string(),
                name,
                url,
                nodes: Vec::new(),
                updated_at: None,
                skipped: 0,
                usage: None,
            };
            cfg.subscriptions.push(sub.clone());
            if let Err(e) = store.save(&cfg) {
                return fail("config", e.to_string());
            }
            ok(json!({ "id": sub.id, "name": sub.name }))
        }
        SubscriptionCmd::List { json } => {
            let _ = json;
            let subscriptions: Vec<Value> = cfg
                .subscriptions
                .iter()
                .map(|s| {
                    json!({
                        "id": s.id,
                        "name": s.name,
                        "nodes": s.nodes.len(),
                        "updated_at": s.updated_at,
                    })
                })
                .collect();
            ok(json!({ "subscriptions": subscriptions }))
        }
        SubscriptionCmd::Refresh { id, json } => {
            let _ = json;
            let idx = match cfg.subscriptions.iter().position(|s| s.id == id) {
                Some(i) => i,
                None => return fail("subscription", format!("subscription not found: {id}")),
            };
            let url = cfg.subscriptions[idx].url.clone();
            let rt = match tokio::runtime::Runtime::new() {
                Ok(rt) => rt,
                Err(e) => return fail("runtime", e.to_string()),
            };
            let feed = match rt.block_on(fetch_feed(&url, Duration::from_secs(10))) {
                Ok(nodes) => nodes,
                Err(e) => return fail("subscription", e.to_string()),
            };
            let count = feed.nodes.len();
            apply_feed(&mut cfg.subscriptions[idx], feed);
            cfg.clear_missing_selection();
            if let Err(e) = store.save(&cfg) {
                return fail("config", e.to_string());
            }
            ok(json!({ "id": id, "nodes": count }))
        }
        SubscriptionCmd::Remove { id } => {
            let before = cfg.subscriptions.len();
            cfg.subscriptions.retain(|s| s.id != id);
            cfg.clear_missing_selection();
            if cfg.subscriptions.len() == before {
                return fail("subscription", format!("subscription not found: {id}"));
            }
            if let Err(e) = store.save(&cfg) {
                return fail("config", e.to_string());
            }
            ok(json!({ "removed": id }))
        }
    }
}

fn qr_cmd(cmd: QrCmd) -> CliResult {
    let (_, cfg) = match load() {
        Ok(v) => v,
        Err(e) => return fail("config", e.to_string()),
    };
    match cmd {
        QrCmd::Generate { id, output } => {
            let server = match cfg.all_servers().find(|s| s.id == id) {
                Some(s) => s,
                None => return fail("server", format!("server not found: {id}")),
            };
            let png = match generate_qrcode_png(server) {
                Ok(png) => png,
                Err(e) => return fail("qr", e.to_string()),
            };
            if let Err(e) = std::fs::write(&output, png) {
                return fail("io", e.to_string());
            }
            ok(json!({ "output": output.to_string_lossy() }))
        }
        QrCmd::Decode { path, json } => {
            let _ = json;
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => return fail("io", e.to_string()),
            };
            let server = match decode_qrcode_png(&bytes) {
                Ok(s) => s,
                Err(e) => return fail("qr", e.to_string()),
            };
            ok(json!(server))
        }
    }
}
