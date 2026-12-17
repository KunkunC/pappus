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
    runtime_dir: Option<PathBuf>,
    runtime_config: Option<tempfile::NamedTempFile>,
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
            runtime_dir: None,
            runtime_config: None,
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
        if let Some(parent) = lock_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(lock_path)?;
        file.try_lock_exclusive()
            .map_err(|_| ProcessError::LockHeld)?;
        self.runtime_dir = lock_path.parent().map(Path::to_path_buf);
        self.lock = Some(file);
        Ok(())
    }

    pub fn is_running(&self) -> bool {
        self.child.is_some()
    }

    // Only reclaim a child recorded by the owner of THIS config directory.
    // Never search or kill other Pappus instances by a shared filename.
    pub fn cleanup_stale_kernels(&self) -> usize {
        let Some(dir) = &self.runtime_dir else {
            return 0;
        };
        let Ok(pid) = std::fs::read_to_string(dir.join("kernel.pid")) else {
            return 0;
        };
        let Some((pid, file)) = pid.split_once(' ') else {
            return 0;
        };
        if pid.parse::<u32>().ok().is_none_or(|v| v < 2)
            || !file.starts_with("pappus-")
            || file.contains('/')
        {
            return 0;
        }
        let cfg = dir.join(file);
        let Ok(out) = StdCommand::new("ps")
            .args(["-ww", "-p", pid, "-o", "command="])
            .output()
        else {
            return 0;
        };
        if String::from_utf8_lossy(&out.stdout)
            .trim_end()
            .ends_with(&format!(" run -c {}", cfg.display()))
            && StdCommand::new("kill")
                .args(["-TERM", pid])
                .status()
                .is_ok_and(|s| s.success())
        {
            let _ = std::fs::remove_file(cfg);
            return 1;
        }
        0
    }

    /// Startup succeeds only once the new process has opened its mixed port.
    pub async fn start_ready(&mut self, bin: &Path, config: &Value) -> Result<(), ProcessError> {
        let host = config["inbounds"][0]["listen"]
            .as_str()
            .unwrap_or("127.0.0.1");
        let port = config["inbounds"][0]["listen_port"]
            .as_u64()
            .unwrap_or_default() as u16;
        let host = match host {
            "0.0.0.0" => "127.0.0.1",
            "::" => "::1",
            other => other,
        };
        self.start(bin, config).await?;
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            if let Some(code) = self.try_reap().await {
                return Err(ProcessError::ChildExited(code));
            }
            if tokio::net::TcpStream::connect((host, port)).await.is_ok() {
                tokio::time::sleep(Duration::from_millis(60)).await;
                if let Some(code) = self.try_reap().await {
                    return Err(ProcessError::ChildExited(code));
                }
                self.last_exit = None;
                return Ok(());
            }
        }
        self.stop().await?;
        Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "mixed port not ready").into())
    }

    pub async fn start(&mut self, bin: &Path, config: &Value) -> Result<(), ProcessError> {
        if self.child.is_some() {
            return Err(ProcessError::AlreadyRunning);
        }
        let dir = self.runtime_dir.clone().unwrap_or_else(std::env::temp_dir);
        let cfg_file = tempfile::Builder::new()
            .prefix("pappus-")
            .suffix(".json")
            .tempfile_in(&dir)?;
        serde_json::to_writer(&cfg_file, config)?;
        let cfg_path = cfg_file.path();
        tracing::info!(bin = %bin.display(), "starting sing-box");
        let mut child = Command::new(bin)
            .arg("run")
            .arg("-c")
            .arg(cfg_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        spawn_output_reader(child.stderr.take(), "sing-box");
        let _ = child.stdout.take();
        if let (Some(dir), Some(pid), Some(name)) =
            (&self.runtime_dir, child.id(), cfg_path.file_name())
        {
            std::fs::write(
                dir.join("kernel.pid"),
                format!("{pid} {}", name.to_string_lossy()),
            )?;
        }
        self.runtime_config = Some(cfg_file);
        self.child = Some(child);
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<(), ProcessError> {
        if let Some(mut child) = self.child.take() {
            tracing::info!("stopping sing-box");
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
        self.runtime_config = None;
        if let Some(dir) = &self.runtime_dir {
            let _ = std::fs::remove_file(dir.join("kernel.pid"));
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
    fn stale_cleanup_is_scoped_to_owner() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = CoreManager::new();
        manager
            .acquire_lock(&dir.path().join("pappus.lock"))
            .unwrap();
        std::fs::write(
            dir.path().join("kernel.pid"),
            format!("{} pappus-wrong.json", std::process::id()),
        )
        .unwrap();
        assert_eq!(manager.cleanup_stale_kernels(), 0);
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
