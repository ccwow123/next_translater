//! 文件日志 + 轮转（保留 20 个）+ 实时事件推送。
//!
//! 脱敏红线：只记后端名、状态码、耗时、块序号；绝不记 Authorization / 密钥 / 请求响应正文。

use crate::paths;
use chrono::Local;
use serde::Serialize;
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};

const MAX_FILES: usize = 20;
const RING_CAP: usize = 800;

#[derive(Serialize, Clone, Debug)]
pub struct LogLine {
    pub ts: String,
    pub level: String,
    pub message: String,
}

struct Inner {
    file: Option<File>,
    ring: VecDeque<LogLine>,
}

static INNER: OnceLock<Mutex<Inner>> = OnceLock::new();
static APP: OnceLock<AppHandle> = OnceLock::new();

fn inner() -> &'static Mutex<Inner> {
    INNER.get_or_init(|| {
        Mutex::new(Inner {
            file: None,
            ring: VecDeque::with_capacity(RING_CAP),
        })
    })
}

pub fn init(app: AppHandle) {
    let _ = APP.set(app);
    let dir = paths::logs_dir();
    let _ = fs::create_dir_all(&dir);
    prune(&dir);

    let name = format!("translate_{}.log", Local::now().format("%Y%m%d_%H%M%S"));
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(name))
        .ok();

    if let Ok(mut g) = inner().lock() {
        g.file = file;
    }
    info("日志系统就绪");
}

fn log_files(dir: &Path) -> Vec<(std::time::SystemTime, PathBuf)> {
    let mut items: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.path()
                .extension()
                .map(|x| x.eq_ignore_ascii_case("log"))
                .unwrap_or(false)
        })
        .filter_map(|e| {
            let t = e.metadata().ok()?.modified().ok()?;
            Some((t, e.path()))
        })
        .collect();
    items.sort();
    items
}

/// 只留最近 MAX_FILES-1 个，给新文件腾位置
fn prune(dir: &Path) {
    let files = log_files(dir);
    let excess = files.len().saturating_sub(MAX_FILES - 1);
    for (_, p) in files.into_iter().take(excess) {
        let _ = fs::remove_file(p);
    }
}

pub fn write(level: &str, message: &str) {
    let now = Local::now();
    let line = LogLine {
        ts: now.format("%H:%M:%S").to_string(),
        level: level.to_string(),
        message: message.to_string(),
    };

    if let Ok(mut g) = inner().lock() {
        if let Some(f) = g.file.as_mut() {
            let _ = writeln!(
                f,
                "[{}] {:<5} {}",
                now.format("%Y-%m-%d %H:%M:%S"),
                level,
                message
            );
            let _ = f.flush();
        }
        g.ring.push_back(line.clone());
        while g.ring.len() > RING_CAP {
            g.ring.pop_front();
        }
    }

    if let Some(app) = APP.get() {
        let _ = app.emit("log://line", &line);
    }

    // 仅开发模式回显到终端：`pnpm tauri dev` 的 cmd 窗口能直接看到。
    // 正式版不输出，避免污染 GUI 进程的 stdout。
    #[cfg(debug_assertions)]
    println!("[{}] {:<5} {}", line.ts, line.level, line.message);
}

pub fn info(m: &str) {
    write("INFO", m)
}
pub fn warn(m: &str) {
    write("WARN", m)
}
pub fn error(m: &str) {
    write("ERROR", m)
}

/// 读日志尾部 N 行：本次运行优先用内存环形缓冲，冷启动时读最近的日志文件
pub fn tail(n: usize) -> Vec<LogLine> {
    if let Ok(g) = inner().lock() {
        if !g.ring.is_empty() {
            let len = g.ring.len();
            let start = len.saturating_sub(n);
            return g.ring.iter().skip(start).cloned().collect();
        }
    }

    let dir = paths::logs_dir();
    if let Some((_, path)) = log_files(&dir).pop() {
        if let Ok(text) = fs::read_to_string(&path) {
            let lines: Vec<&str> = text.lines().collect();
            let start = lines.len().saturating_sub(n);
            let parsed: Vec<LogLine> = lines[start..]
                .iter()
                .filter_map(|raw| {
                    // 形如 [2026-11-01 12:00:00] INFO  message
                    let raw = raw.trim();
                    let (stamp, rest) = raw.strip_prefix('[')?.split_once(']')?;
                    let rest = rest.trim_start();
                    let (level, message) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                    let ts = stamp.rsplit_once(' ').map(|(_, t)| t).unwrap_or(stamp);
                    Some(LogLine {
                        ts: ts.to_string(),
                        level: level.trim().to_string(),
                        message: message.trim().to_string(),
                    })
                })
                .collect();
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    inner()
        .lock()
        .map(|g| {
            let len = g.ring.len();
            let start = len.saturating_sub(n);
            g.ring.iter().skip(start).cloned().collect()
        })
        .unwrap_or_default()
}

pub fn open_dir() -> Result<(), String> {
    let dir = paths::logs_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer")
        .arg(dir.as_os_str())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_into_ring() {
        write("INFO", "单元测试一行");
        let lines = tail(10);
        assert!(lines.iter().any(|l| l.message.contains("单元测试一行")));
    }
}
