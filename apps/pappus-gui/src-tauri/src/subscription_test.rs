//! True loopback forwarding through the same commands used by the webview.
//! Only Tauri's window runtime is mocked. No OS proxy changes or public hosts.
use super::commands::*;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::{
    config_path, lock_path,
    model::{AppConfig, ProxyMode},
    store::ConfigStore,
};
use pappus_core::logging::LogHandle;
use serde_json::json;
use std::{path::Path, time::Duration};
use tauri::Manager;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Mutex,
};

async fn port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

async fn http(bodies: Vec<String>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        for body in bodies.into_iter().cycle() {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0; 4096];
            let _ = socket.read(&mut buf).await;
            let response=format!("HTTP/1.1 200 OK\r\nSubscription-Userinfo: upload=1; download=2; total=50\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
            let _ = socket.write_all(response.as_bytes()).await;
        }
    });
    port
}

async fn through(mixed: u16) -> String {
    tokio::time::timeout(Duration::from_secs(5),async {
        let mut s=TcpStream::connect(("127.0.0.1",mixed)).await.unwrap();
        s.write_all(b"GET http://127.0.0.1:1/path HTTP/1.1\r\nHost: 127.0.0.1:1\r\nConnection: close\r\n\r\n").await.unwrap();
        let mut buf=String::new();
        s.read_to_string(&mut buf).await.unwrap();
        buf.split("\r\n\r\n").last().unwrap().to_owned()
    }).await.unwrap()
}

#[tokio::test]
async fn import_switch_refresh_and_rollback() {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../resources/sing-box/sing-box");
    if !bin.is_file() {
        eprintln!("run scripts/ensure-singbox.sh to exercise forwarding");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("PAPPUS_CONFIG_DIR", dir.path());
    let log = pappus_core::logging::init_logging(&Default::default(), &dir.path().join("logs"));
    let (a, b) = (http(vec!["A".into()]).await, http(vec!["B".into()]).await);
    let (p, q) = (port().await, port().await);
    let mut relay = CoreManager::new();
    let incoming = |name: &str, port: u16| json!({"type":"shadowsocks","tag":name,"listen":"127.0.0.1","listen_port":port,"method":"aes-128-gcm","password":"test-only"});
    let route = |name: &str, port: u16| json!({"inbound":name,"action":"route","outbound":"direct","override_port":port});
    let server = json!({
        "inbounds":[incoming("a",p),incoming("b",q)],
        "outbounds":[{"type":"direct","tag":"direct"}],
        "route":{"rules":[route("a",a),route("b",b)]}
    });
    relay.start_ready(&bin, &server).await.unwrap();
    let mut cfg = AppConfig {
        mode: ProxyMode::Manual,
        singbox_bin: Some(bin.to_string_lossy().into_owned()),
        ..Default::default()
    };
    // Reserve adjacent ports on systems with sequential ephemeral port allocation.
    let (mixed, controller) = loop {
        let mixed = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = mixed.local_addr().unwrap().port();
        if let Ok(controller) = TcpListener::bind(("127.0.0.1", port.saturating_add(1))).await {
            break (mixed, controller);
        }
    };
    cfg.proxy.mixed_port = mixed.local_addr().unwrap().port();
    ConfigStore::new(config_path()).save(&cfg).unwrap();
    let line = |name: &str, port: u16| {
        format!("  - {{name: {name}, type: ss, server: 127.0.0.1, port: {port}, cipher: aes-128-gcm, password: test-only}}")
    };
    let one = line("A", p);
    let two = line("B", q);
    let invalid="  - {name: Bad, type: ss, server: 127.0.0.1, port: 1, cipher: broken, password: test-only}";
    let provider = http(vec![
        format!("proxies:\n{one}\n{two}\n{invalid}"),
        format!("proxies:\n{two}\n{one}"),
        "proxies: []".into(),
        format!("proxies:\n{one}"),
    ])
    .await;
    let app = tauri::test::mock_app();
    let mut manager = CoreManager::new();
    manager.acquire_lock(&lock_path()).unwrap();
    app.manage(AppState {
        manager: Mutex::new(manager),
        logs: LogHandle {
            ring: Default::default(),
            dir: dir.path().to_owned(),
        },
        pac: Mutex::new(None),
        warning: Mutex::new(None),
        enabled: Mutex::new(false),
    });
    let handle = || app.handle().clone();
    let state = || app.state::<AppState>();
    let sub = add_subscription(
        state(),
        handle(),
        "fixture".into(),
        format!("http://127.0.0.1:{provider}/sub?token=secret"),
    )
    .await
    .unwrap();
    assert_eq!(sub.url, "127.0.0.1");
    assert!(sub.nodes.iter().all(|s| s.password.is_empty()));
    assert_eq!(sub.usage.as_ref().unwrap().used, 3);
    edit_subscription(
        state(),
        handle(),
        sub.id.clone(),
        "renamed".into(),
        String::new(),
    )
    .await
    .unwrap();
    assert_eq!(load_cfg().unwrap().subscriptions[0].name, "renamed");
    assert!(edit_subscription(
        state(),
        handle(),
        sub.id.clone(),
        "unused".into(),
        "file:///bad".into()
    )
    .await
    .is_err());
    assert_eq!(load_cfg().unwrap().subscriptions[0].name, "renamed");
    drop((mixed, controller));
    if let Err(e) = set_proxy_enabled(state(), handle(), true, None).await {
        panic!("{e}: {:?}", log.ring.read().unwrap());
    }
    assert_eq!(through(cfg.proxy.mixed_port).await, "A");
    assert!(get_traffic().await.is_ok());
    let qr = generate_qrcode(sub.nodes[0].id.clone()).await.unwrap();
    assert_eq!(decode_qrcode_image(qr).await.unwrap().port, p);
    let selected = sub.nodes[1].id.clone();
    select_server(state(), handle(), selected.clone())
        .await
        .unwrap();
    assert_eq!(through(cfg.proxy.mixed_port).await, "B");
    assert!(select_server(state(), handle(), sub.nodes[2].id.clone())
        .await
        .is_err());
    assert_eq!(through(cfg.proxy.mixed_port).await, "B");
    assert_eq!(
        refresh_subscription(state(), handle(), sub.id.clone())
            .await
            .unwrap(),
        2
    );
    let current = get_state(state(), handle()).await.unwrap();
    assert_eq!(current.selected_server.as_ref(), Some(&selected));
    assert_eq!(current.subscriptions[0].nodes[0].id, selected);
    assert!(refresh_subscription(state(), handle(), sub.id.clone())
        .await
        .is_err());
    assert!(refresh_subscription(state(), handle(), sub.id.clone())
        .await
        .is_err());
    assert!(remove_subscription(state(), handle(), sub.id.clone())
        .await
        .is_err());
    assert_eq!(through(cfg.proxy.mixed_port).await, "B");
    set_proxy_enabled(state(), handle(), false, None)
        .await
        .unwrap();
    remove_subscription(state(), handle(), sub.id)
        .await
        .unwrap();
    assert!(load_cfg().unwrap().selected_server.is_none());
    relay.stop().await.unwrap();
    std::env::remove_var("PAPPUS_CONFIG_DIR");
}
