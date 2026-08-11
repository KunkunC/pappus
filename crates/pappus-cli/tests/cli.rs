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
        .args(["run", "--singbox-bin", "/nonexistent/sing-box"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("No such file"));
}

#[test]
fn run_without_bin_reports_config_error() {
    let dir = tempfile::tempdir().unwrap();
    bin(dir.path())
        .args(["run"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("not configured"));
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
