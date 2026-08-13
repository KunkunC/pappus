use crate::config::model::LogSettings;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

pub const RING_CAPACITY: usize = 2000;

#[derive(Clone)]
pub struct LogHandle {
    pub ring: Arc<RwLock<VecDeque<String>>>,
    pub dir: PathBuf,
}

impl LogHandle {
    pub fn clear(&self) {
        if let Ok(mut ring) = self.ring.write() {
            ring.clear();
        }
    }
}

pub fn redact(input: &str) -> String {
    let mut out = input.to_string();
    let mut start = 0;
    while let Some(pos) = out[start..].find("\"password\":\"") {
        let s = start + pos + "\"password\":\"".len();
        if let Some(e) = out[s..].find('"') {
            out.replace_range(s..s + e, "***");
            start = s + 3;
        } else {
            break;
        }
    }
    let mut idx = 0;
    while let Some(scheme_end) = out[idx..].find("://") {
        let s = idx + scheme_end + 3;
        if let Some(at) = out[s..].find('@') {
            let e = s + at;
            out.replace_range(s..e, "***");
            idx = e + 3;
        } else {
            idx = s;
        }
    }
    out
}

pub fn init_logging(settings: &LogSettings, dir: &Path) -> LogHandle {
    use tracing_subscriber::EnvFilter;
    let ring = Arc::new(RwLock::new(VecDeque::new()));
    let file = Arc::new(Mutex::new(FileWriter::new(
        dir,
        settings.max_size_mb * 1024 * 1024,
        settings.max_files,
    )));
    let writer = MultiWriter {
        ring: RingWriter {
            ring: ring.clone(),
            capacity: RING_CAPACITY,
        },
        file,
    };
    // 框架类目标默认压到 warn，避免 trace 级别时 tao/wry 刷屏
    let filter = EnvFilter::new(format!("{},tao=warn,wry=warn", settings.level));
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    if settings.format == "json" {
        builder.json().with_writer(move || writer.clone()).init();
    } else {
        builder.with_writer(move || writer.clone()).init();
    }
    LogHandle {
        ring,
        dir: dir.to_path_buf(),
    }
}

pub struct FileWriter {
    current: PathBuf,
    max_size: u64,
    max_files: u32,
    size: u64,
    file: File,
}

impl FileWriter {
    pub fn new(dir: &Path, max_size: u64, max_files: u32) -> Self {
        std::fs::create_dir_all(dir).ok();
        let current = dir.join("pappus.log");
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&current)
            .unwrap();
        let size = file.metadata().map(|m| m.len()).unwrap_or(0);
        Self {
            current,
            max_size,
            max_files,
            size,
            file,
        }
    }

    fn shifted(&self, n: u32) -> PathBuf {
        PathBuf::from(format!("{}.{}", self.current.display(), n))
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file.flush()?;
        for i in (1..self.max_files).rev() {
            let from = self.shifted(i);
            if from.exists() {
                let _ = std::fs::rename(&from, self.shifted(i + 1));
            }
        }
        let _ = std::fs::rename(&self.current, self.shifted(1));
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.current)?;
        self.size = 0;
        Ok(())
    }
}

impl Write for FileWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.size += buf.len() as u64;
        if self.size > self.max_size {
            self.rotate()?;
        }
        self.file.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

#[derive(Clone)]
pub struct RingWriter {
    pub ring: Arc<RwLock<VecDeque<String>>>,
    pub capacity: usize,
}

impl Write for RingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let line = String::from_utf8_lossy(buf).into_owned();
        let mut ring = self
            .ring
            .write()
            .map_err(|_| io::Error::other("ring poisoned"))?;
        if ring.len() >= self.capacity {
            ring.pop_front();
        }
        ring.push_back(line);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Clone)]
struct MultiWriter {
    ring: RingWriter,
    file: Arc<Mutex<FileWriter>>,
}

impl Write for MultiWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let clean = redact(&String::from_utf8_lossy(buf));
        self.ring.write(clean.as_bytes())?;
        self.file
            .lock()
            .map_err(|_| io::Error::other("file lock poisoned"))?
            .write(clean.as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.ring.flush()?;
        self.file
            .lock()
            .map_err(|_| io::Error::other("file lock poisoned"))?
            .flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn redact_json_password() {
        let out = redact(r#"{"password":"secret123"}"#);
        assert!(!out.contains("secret123"));
        assert!(out.contains("***"));
    }

    #[test]
    fn redact_share_link() {
        let out = redact("trojan://secret123@example.com:443");
        assert!(!out.contains("secret123"));
        assert!(out.contains("***"));
    }

    #[test]
    fn file_writer_rotates() {
        let dir = tempfile::tempdir().unwrap();
        let mut w = FileWriter::new(dir.path(), 100, 3);
        let blob = vec![b'x'; 40];
        for _ in 0..6 {
            w.write_all(&blob).unwrap();
        }
        assert!(dir.path().join("pappus.log.1").exists());
    }

    #[test]
    fn ring_has_capacity() {
        let ring = Arc::new(std::sync::RwLock::new(VecDeque::new()));
        let mut w = RingWriter {
            ring: ring.clone(),
            capacity: 2000,
        };
        for i in 0..2100u32 {
            w.write_all(format!("line {i}\n").as_bytes()).unwrap();
        }
        assert_eq!(ring.read().unwrap().len(), 2000);
    }

    #[test]
    fn clear_empties_ring() {
        let ring = Arc::new(std::sync::RwLock::new(VecDeque::from(vec![
            "a".into(),
            "b".into(),
        ])));
        let handle = LogHandle {
            ring: ring.clone(),
            dir: std::env::temp_dir(),
        };
        handle.clear();
        assert_eq!(ring.read().unwrap().len(), 0);
    }
}
