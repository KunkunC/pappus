use clap::{Parser, Subcommand, ValueEnum};
use pappus_core::backend::config::build_singbox_config;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::model::{ProxyMode, Server, ServerType};
use pappus_core::config::store::ConfigStore;
use pappus_core::config::{config_path, lock_path};
use pappus_core::server::{add_server, remove_server, update_server};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::sync::watch;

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
        cmd: ServersCmd,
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
}

#[derive(Subcommand)]
enum ServersCmd {
    Add {
        #[arg(value_enum)]
        type_: TypeArg,
        name: String,
        host: String,
        port: u16,
        password: String,
        #[arg(long)]
        cipher: Option<String>,
        #[arg(long)]
        sni: Option<String>,
        #[arg(long, default_value_t = true)]
        udp: bool,
    },
    List {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    Remove {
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
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum TypeArg {
    Trojan,
    Shadowsocks,
}

impl From<TypeArg> for ServerType {
    fn from(t: TypeArg) -> Self {
        match t {
            TypeArg::Trojan => ServerType::Trojan,
            TypeArg::Shadowsocks => ServerType::Shadowsocks,
        }
    }
}

#[derive(Subcommand)]
enum ModeCmd {
    Set { mode: ModeArg },
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Global,
    Pac,
    Manual,
}

impl From<ModeArg> for ProxyMode {
    fn from(m: ModeArg) -> Self {
        match m {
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
        Commands::Servers { cmd } => servers_cmd(cmd),
        Commands::Run { singbox_bin } => run_cmd(singbox_bin),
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
    ok(json!({
        "running": running,
        "mode": cfg.mode,
        "selected_server": cfg.selected_server,
    }))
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
        Ok((_, cfg)) => ok(json!({ "valid": true, "servers": cfg.servers.len() })),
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
        } => {
            let server = Server {
                id: String::new(),
                type_: type_.into(),
                name,
                host,
                port,
                password,
                cipher,
                sni,
                udp,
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
                .servers
                .iter()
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
    let bin = match singbox_bin {
        Some(b) => b,
        None => match cfg.singbox_bin.as_ref() {
            Some(b) => PathBuf::from(b),
            None => return fail("backend", "singbox binary not configured".into()),
        },
    };
    let mut manager = CoreManager::new();
    if let Err(e) = manager.acquire_lock(&lock_path()) {
        return fail("lock", format!("another instance is running: {e}"));
    }
    let sb_cfg = match build_singbox_config(&cfg) {
        Ok(v) => v,
        Err(e) => return fail("backend", e.to_string()),
    };
    let (tx, rx) = watch::channel(false);
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async move {
        let supervise = manager.run_supervised(&bin, &sb_cfg, rx);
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
