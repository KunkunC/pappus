use assert_cmd::Command;
use predicates::prelude::*;
use std::path::Path;

fn bin(dir: &Path) -> Command {
    let mut cmd = Command::cargo_bin("pappus-cli").unwrap();
    cmd.env("PAPPUS_CONFIG_DIR", dir);
    cmd
}

#[test]
fn servers_crud_and_mode() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path())
        .args([
            "servers",
            "add",
            "trojan",
            "demo",
            "example.com",
            "443",
            "pw",
            "--sni",
            "cdn.example.com",
        ])
        .assert()
        .success();
    bin(dir.path())
        .args(["servers", "list", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("demo"));
    bin(dir.path())
        .args(["mode", "set", "pac"])
        .assert()
        .success();
    bin(dir.path())
        .args(["config", "validate"])
        .assert()
        .success();
    bin(dir.path())
        .args(["status", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"running\": false"));
}

#[test]
fn run_with_missing_binary_fails() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path())
        .args([
            "servers",
            "add",
            "trojan",
            "demo",
            "example.com",
            "443",
            "pw",
        ])
        .assert()
        .success();
    bin(dir.path())
        .args(["mode", "set", "manual"])
        .assert()
        .success();
    bin(dir.path())
        .args(["run", "--singbox-bin", "/nonexistent/sing-box"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("no sing-box binary found"));
}

#[test]
fn run_without_bin_reports_config_error() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path())
        .args(["mode", "set", "manual"])
        .assert()
        .success();
    bin(dir.path())
        .args(["run"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("no sing-box binary found"));
}

#[test]
fn status_reports_kernel_when_bundled() {
    let dir = tempfile::tempdir().unwrap();
    let out = bin(dir.path()).args(["status", "--json"]).output().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    if v["data"]["kernel"].is_null() {
        eprintln!("skipped: no bundled kernel in dev tree");
    } else {
        assert!(v["data"]["kernel"]["version"]
            .as_str()
            .unwrap_or("")
            .contains("1.13"));
    }
}

#[test]
fn diagnose_json_contains_schema() {
    let dir = tempfile::tempdir().unwrap();
    let out = bin(dir.path())
        .args(["diagnose", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["data"]["schema"], "diagnose.v1");
    assert!(v["data"]["config"].is_object());
}

#[test]
fn proxy_dry_run_prints_commands() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path())
        .args(["proxy", "apply", "--mode", "pac", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"ok\": true"));
    bin(dir.path())
        .args(["proxy", "clear", "--dry-run"])
        .assert()
        .success();
}

#[test]
fn subscription_add_list_remove() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path())
        .args(["subscription", "add", "sub", "http://127.0.0.1:1/sub"])
        .assert()
        .success();
    let list = bin(dir.path())
        .args(["subscription", "list", "--json"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert!(v["data"]["subscriptions"][0]["name"] == "sub");
    let id = v["data"]["subscriptions"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    bin(dir.path())
        .args(["subscription", "remove", &id])
        .assert()
        .success();
    let list2 = bin(dir.path())
        .args(["subscription", "list", "--json"])
        .output()
        .unwrap();
    let v2: serde_json::Value = serde_json::from_slice(&list2.stdout).unwrap();
    assert_eq!(v2["data"]["subscriptions"].as_array().unwrap().len(), 0);
}

#[test]
fn qr_generate_and_decode_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("qr.png");
    bin(dir.path())
        .args([
            "servers",
            "add",
            "shadowsocks",
            "demo",
            "1.2.3.4",
            "8388",
            "pwd",
            "--cipher",
            "aes-256-gcm",
        ])
        .assert()
        .success();
    let list = bin(dir.path())
        .args(["servers", "list", "--json"])
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    let id = v["data"]["servers"][0]["id"].as_str().unwrap().to_string();
    bin(dir.path())
        .args(["qr", "generate", &id, "--output", out.to_str().unwrap()])
        .assert()
        .success();
    assert!(out.exists());
    bin(dir.path())
        .args(["qr", "decode", out.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("1.2.3.4"));
}
