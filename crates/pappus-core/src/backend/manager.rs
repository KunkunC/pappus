use fs2::FileExt;
use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command as StdCommand, Stdio};
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::watch;

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("backend already running")]
    AlreadyRunning,
    #[error("lock held by another instance")]
    LockHeld,
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("too many restarts")]
    TooManyRestarts,
    #[error("child exited with code {0}")]
    ChildExited(i32),
}

pub struct CoreManager {
    child: Option<Child>,
    lock: Option<File>,
    last_exit: Option<i32>,
    restarts: Vec<Instant>,
    max_restarts: u32,
    window: Duration,
}

impl CoreManager {
    pub fn new() -> Self {
        Self {
            child: None,
            lock: None,
            last_exit: None,
            restarts: Vec::new(),
            max_restarts: 3,
            window: Duration::from_secs(30),
        }
    }

    /// 子进程最近一次退出码（用于看护与诊断）。
    pub fn last_exit(&self) -> Option<i32> {
        self.last_exit
    }

    /// 非阻塞回收已退出的子进程；返回退出码表示"检测到退出"。
    pub async fn try_reap(&mut self) -> Option<i32> {
        let code = {
            let child = self.child.as_mut()?;
            let status = child.try_wait().ok().flatten()?;
            status.code().unwrap_or(-1)
        };
        self.last_exit = Some(code);
        self.child = None;
        Some(code)
    }

    pub fn acquire_lock(&mut self, lock_path: &Path) -> Result<(), ProcessError> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(lock_path)?;
        file.try_lock_exclusive()
            .map_err(|_| ProcessError::LockHeld)?;
        self.lock = Some(file);
        Ok(())
    }

    pub fn is_running(&self) -> bool {
        self.child.is_some()
    }

    fn temp_config_path() -> PathBuf {
        std::env::temp_dir().join("pappus-singbox.json")
    }

    /// 清理上次异常退出残留的 sing-box 进程（以我们的临时配置路径为标识）。
    /// 返回清理的进程数。崩溃/强退后端口仍被占用时，启动阶段调用可自愈。
    pub fn cleanup_stale_kernels() -> usize {
        let full = Self::temp_config_path().to_string_lossy().into_owned();
        let patterns = [full, "pappus-singbox.json".to_string()];
        let mut pids = Vec::new();
        for pat in &patterns {
            if let Ok(out) = StdCommand::new("pgrep").args(["-f", pat]).output() {
                let text = String::from_utf8_lossy(&out.stdout);
                pids.extend(text.split_whitespace().map(|s| s.to_string()));
            }
        }
        pids.sort();
        pids.dedup();
        let mut killed = 0;
        for pid in &pids {
            if let Ok(status) = StdCommand::new("kill").args(["-9", pid]).status() {
                if status.success() {
                    killed += 1;
                }
            }
        }
        if killed > 0 {
            tracing::info!(killed, "cleaned up stale sing-box processes");
        }
        killed
    }

    pub async fn start(&mut self, bin: &Path, config: &Value) -> Result<(), ProcessError> {
        if self.child.is_some() {
            return Err(ProcessError::AlreadyRunning);
        }
        let cfg_path = Self::temp_config_path();
        std::fs::write(&cfg_path, serde_json::to_vec(config)?)?;
        tracing::info!(bin = %bin.display(), "starting sing-box");
        let mut child = Command::new(bin)
            .arg("run")
            .arg("-c")
            .arg(&cfg_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        spawn_output_reader(child.stderr.take(), "sing-box");
        let _ = child.stdout.take();
        self.child = Some(child);
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<(), ProcessError> {
        if let Some(mut child) = self.child.take() {
            tracing::info!("stopping sing-box");
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
        Ok(())
    }

    pub async fn run_supervised(
        &mut self,
        bin: &Path,
        config: &Value,
        mut stop: watch::Receiver<bool>,
    ) -> Result<(), ProcessError> {
        loop {
            if *stop.borrow() {
                self.stop().await?;
                return Ok(());
            }
            self.start(bin, config).await?;
            let exit = tokio::select! {
                _ = stop.changed() => {
                    self.stop().await?;
                    return Ok(());
                }
                status = self.child.as_mut().expect("child just started").wait() => status,
            };
            self.child = None;
            let code = exit.map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
            tracing::warn!(code, "sing-box exited");
            if *stop.borrow() {
                return Ok(());
            }
            if code != 0 {
                return Err(ProcessError::ChildExited(code));
            }
            self.restarts.push(Instant::now());
            self.restarts.retain(|t| t.elapsed() < self.window);
            if self.restarts.len() as u32 > self.max_restarts {
                return Err(ProcessError::TooManyRestarts);
            }
            tokio::time::sleep(Duration::from_secs(1 << (self.restarts.len() - 1))).await;
        }
    }
}

fn spawn_output_reader(pipe: Option<tokio::process::ChildStderr>, tag: &'static str) {
    let Some(stderr) = pipe else {
        return;
    };
    tokio::spawn(async move {
        let mut reader = BufReader::new(stderr);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf).await {
                Ok(0) => break,
                Ok(_) => {}
                Err(_) => break,
            }
            let raw = String::from_utf8_lossy(&buf);
            let line = sanitize_log_line(&raw);
            if line.is_empty() {
                continue;
            }
            if line.contains("FATAL") || line.contains("ERROR") {
                tracing::error!("[{tag}] {line}");
            } else {
                tracing::info!("[{tag}] {line}");
            }
        }
    });
}

pub fn sanitize_log_line(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in strip_ansi(input).chars() {
        // 丢弃替换字符与控制字符（保留换行/制表），避免日志出现"带叉的框"
        if c == '\u{fffd}' || (c < ' ' && c != '\t' && c != '\n') {
            continue;
        }
        out.push(c);
    }
    out.trim().to_string()
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // 跳过 CSI 序列 \x1b[...m 以及 OSC 序列 \x1b]...\x07 / \x1b\\
            if chars.peek() == Some(&'[') {
                chars.next();
                for n in chars.by_ref() {
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            } else if chars.peek() == Some(&']') {
                chars.next();
                for n in chars.by_ref() {
                    if n == '\x07' || n == '\\' {
                        if n == '\\' {
                            chars.next();
                        }
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl Default for CoreManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;
    use tokio::sync::watch;

    /// 进程类测试共用串行锁，避免并行执行时子进程/信号互相干扰
    static PROCESS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn strips_ansi_codes() {
        let raw = "\u{1b}[31mERROR\u{1b}[0m line";
        assert_eq!(strip_ansi(raw), "ERROR line");
        assert_eq!(strip_ansi("plain"), "plain");
    }

    #[test]
    fn sanitizes_control_and_replacement_chars() {
        assert_eq!(sanitize_log_line("ok\u{fffd}\u{0007}done"), "okdone");
        assert_eq!(sanitize_log_line("\u{1b}[36mINFO\u{1b}[0m x"), "INFO x");
    }

    fn stub(code: i32) -> (std::path::PathBuf, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("stub");
        std::fs::write(&p, format!("#!/bin/sh\nexit {code}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        (p, dir)
    }

    #[tokio::test]
    async fn lock_is_exclusive() {
        let dir = tempfile::tempdir().unwrap();
        let lock_path = dir.path().join("pappus.lock");
        let mut m1 = CoreManager::new();
        let mut m2 = CoreManager::new();
        m1.acquire_lock(&lock_path).unwrap();
        assert!(matches!(
            m2.acquire_lock(&lock_path),
            Err(ProcessError::LockHeld)
        ));
    }

    #[tokio::test]
    async fn start_and_stop() {
        let _guard = PROCESS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let mut m = CoreManager::new();
        m.acquire_lock(&dir.path().join("pappus.lock")).unwrap();
        let (bin, _keep) = stub(0);
        m.start(&bin, &json!({"x": 1})).await.unwrap();
        assert!(m.is_running());
        m.stop().await.unwrap();
        assert!(!m.is_running());
    }

    #[tokio::test]
    async fn nonzero_exit_reported() {
        let _guard = PROCESS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let mut m = CoreManager::new();
        m.acquire_lock(&dir.path().join("pappus.lock")).unwrap();
        let (_tx, rx) = watch::channel(false);
        let (bin, _keep) = stub(1);
        let err = m.run_supervised(&bin, &json!({"x": 1}), rx).await;
        assert!(
            matches!(err, Err(ProcessError::ChildExited(1))),
            "got {err:?}"
        );
    }

    #[tokio::test]
    async fn too_many_restarts() {
        let _guard = PROCESS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let mut m = CoreManager::new();
        m.acquire_lock(&dir.path().join("pappus.lock")).unwrap();
        let (_tx, rx) = watch::channel(false);
        let (bin, _keep) = stub(0);
        let err = m.run_supervised(&bin, &json!({"x": 1}), rx).await;
        assert!(
            matches!(err, Err(ProcessError::TooManyRestarts)),
            "got {err:?}"
        );
    }

    #[test]
    fn cleanup_stale_kernels_kills_marked_processes() {
        let _guard = PROCESS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // 启动一个带标记的假进程，验证启动自愈逻辑能回收残留内核
        let Ok(mut child) = StdCommand::new("bash")
            .args(["-c", "exec -a pappus-singbox.json sleep 60"])
            .spawn()
        else {
            return;
        };
        std::thread::sleep(std::time::Duration::from_millis(300));
        let can_list = StdCommand::new("pgrep")
            .args(["-f", "pappus-singbox.json"])
            .output()
            .map(|o| !o.stdout.is_empty())
            .unwrap_or(false);
        if !can_list {
            let _ = child.kill();
            eprintln!("skipped: pgrep unavailable in sandbox");
            return;
        }
        let killed = CoreManager::cleanup_stale_kernels();
        assert!(killed >= 1, "expected to kill at least one stale process");
    }

    #[tokio::test]
    async fn try_reap_detects_exit() {
        let _guard = PROCESS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let stub = dir.path().join("stub");
        std::fs::write(&stub, "#!/bin/sh\nsleep 0.2\nexit 0\n").unwrap();
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut m = CoreManager::new();
        m.start(&stub, &json!({"x": 1})).await.unwrap();
        assert!(m.is_running());
        // 并行测试环境下子进程回收可能有延迟，轮询等待而不是固定 sleep。
        let mut exited = None;
        for _ in 0..50 {
            if let Some(code) = m.try_reap().await {
                exited = Some(code);
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(exited, Some(0));
        assert!(!m.is_running());
        assert_eq!(m.last_exit(), Some(0));
    }
}
