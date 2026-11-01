//! 批量翻译流水线：目录递归收集 → 逐文件分块翻译 → 桌面报告。
//! 计费类专用 API 强制并行 1（沿用旧版约束），LLM 类按用户设置并行。

use crate::logging;
use crate::providers::{self, TranslateOne};
use crate::store::schema::AppConfig;
use crate::text::preserve::{self, Hooks};
use crate::text::{lang, prompt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Emitter};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

pub const TEXT_EXTS: [&str; 5] = ["md", "markdown", "txt", "text", "json"];

#[derive(Deserialize, Clone, Debug)]
pub struct BatchReq {
    pub paths: Vec<String>,
    pub backend: String,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub system: String,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    #[serde(default)]
    pub retry: u32,
    #[serde(default = "default_parallel")]
    pub parallel: u32,
    #[serde(default)]
    pub skip_existing: bool,
}

fn default_max_tokens() -> u32 {
    4096
}
fn default_parallel() -> u32 {
    3
}

#[derive(Serialize, Clone, Debug)]
pub struct FileEntry {
    pub path: String,
    pub name: String,
    pub chars: usize,
    pub tokens: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct BatchRow {
    pub path: String,
    pub name: String,
    pub chars: usize,
    pub tokens: usize,
    pub status: String,
    pub message: String,
}

#[derive(Serialize, Clone)]
pub struct FileEvent {
    pub job: u64,
    pub index: usize,
    pub status: String,
    pub message: String,
}

#[derive(Serialize, Clone)]
pub struct ProgressEvent {
    pub job: u64,
    pub done: usize,
    pub total: usize,
}

#[derive(Serialize, Clone)]
pub struct ReportEvent {
    pub job: u64,
    pub path: String,
    pub summary: String,
}

pub struct BatchShared {
    pub job: u64,
    pub paused: AtomicBool,
    pub notify: Notify,
    pub cancel: CancellationToken,
    pub rows: Mutex<Vec<BatchRow>>,
    pub done: AtomicUsize,
    pub total: AtomicUsize,
}

pub type Shared = Arc<BatchShared>;

fn registry() -> &'static Mutex<HashMap<u64, Shared>> {
    static R: OnceLock<Mutex<HashMap<u64, Shared>>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn register(shared: Shared) {
    if let Ok(mut g) = registry().lock() {
        g.insert(shared.job, shared);
    }
}

pub fn get(job: u64) -> Option<Shared> {
    registry().lock().ok()?.get(&job).cloned()
}

pub fn unregister(job: u64) {
    if let Ok(mut g) = registry().lock() {
        g.remove(&job);
    }
}

impl BatchShared {
    pub fn rows_snapshot(&self) -> Vec<BatchRow> {
        self.rows.lock().map(|g| g.clone()).unwrap_or_default()
    }

    fn set_row(&self, index: usize, status: &str, message: &str) {
        if let Ok(mut g) = self.rows.lock() {
            if let Some(row) = g.get_mut(index) {
                row.status = status.to_string();
                row.message = message.to_string();
            }
        }
    }
}

/// 递归收集文本文件
pub fn collect(inputs: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for input in inputs {
        let p = PathBuf::from(input);
        if p.is_dir() {
            let mut stack = vec![p];
            while let Some(dir) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for e in entries.flatten() {
                    let path = e.path();
                    if path.is_dir() {
                        stack.push(path);
                    } else if is_text_file(&path) {
                        out.push(path);
                    }
                }
            }
        } else if p.is_file() && is_text_file(&p) {
            out.push(p);
        }
    }
    out.sort();
    out.dedup();
    out
}

fn is_text_file(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| TEXT_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// 粗略 token 估算：ASCII 4 字符≈1 token，CJK 1 字符≈1 token
pub fn estimate_tokens(text: &str) -> usize {
    let mut ascii = 0usize;
    let mut cjk = 0usize;
    for c in text.chars() {
        if c.is_ascii() {
            ascii += 1;
        } else {
            cjk += 1;
        }
    }
    ascii.div_ceil(4) + cjk
}

pub fn entries_of(paths: &[PathBuf]) -> Vec<FileEntry> {
    paths
        .iter()
        .map(|p| {
            let text = crate::store::atomic::read_text(p).unwrap_or_default();
            FileEntry {
                path: p.to_string_lossy().to_string(),
                name: p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                chars: text.chars().count(),
                tokens: estimate_tokens(&text),
            }
        })
        .collect()
}

async fn wait_while_paused(shared: &BatchShared) {
    while shared.paused.load(Ordering::Relaxed) {
        shared.notify.notified().await;
    }
}

/// 跑完整批。返回桌面报告路径与汇总文本。
pub async fn run(
    app: AppHandle,
    shared: Shared,
    cfg: AppConfig,
    req: BatchReq,
) -> Result<(String, String), String> {
    let target = providers::resolve(&cfg, &req.backend)?;
    let from = lang::normalize(&req.from);
    let to = lang::normalize(&req.to);
    let suffix = lang::for_filename(&to);

    let system = if req.system.trim().is_empty() {
        prompt::build_system_prompt(&from, &to)
    } else {
        req.system.clone()
    };

    let paths = collect(&req.paths);
    if paths.is_empty() {
        return Err("没有找到可翻译的文本文件".into());
    }

    let rows: Vec<BatchRow> = paths
        .iter()
        .map(|p| {
            let text = crate::store::atomic::read_text(p).unwrap_or_default();
            BatchRow {
                path: p.to_string_lossy().to_string(),
                name: p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                chars: text.chars().count(),
                tokens: estimate_tokens(&text),
                status: "pending".into(),
                message: String::new(),
            }
        })
        .collect();

    let total = rows.len();
    shared.total.store(total, Ordering::Relaxed);
    if let Ok(mut g) = shared.rows.lock() {
        *g = rows;
    }

    // 计费 API 强制串行
    let parallel = if target.kind.is_quota_api() {
        1
    } else {
        req.parallel.max(1) as usize
    };
    logging::info(&format!(
        "批量开始 job={} 文件{} 并行{} backend={}",
        shared.job, total, parallel, target.label
    ));

    let semaphore = Arc::new(tokio::sync::Semaphore::new(parallel));
    let mut handles = Vec::with_capacity(total);

    for index in 0..total {
        let app = app.clone();
        let shared = shared.clone();
        let sem = semaphore.clone();
        let target = target.clone();
        let from = from.clone();
        let to = to.clone();
        let system = system.clone();
        let suffix = suffix.clone();
        let path = paths[index].clone();
        let retry = req.retry;
        let max_tokens = req.max_tokens;
        let skip = req.skip_existing;

        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire().await;
            if shared.cancel.is_cancelled() {
                return;
            }
            wait_while_paused(&shared).await;

            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let ext = path
                .extension()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let out_path = path.with_file_name(format!(
                "{stem}-{suffix}翻译{}",
                if ext.is_empty() {
                    String::new()
                } else {
                    format!(".{ext}")
                }
            ));

            let emit = |status: &str, message: &str| {
                shared.set_row(index, status, message);
                let _ = app.emit(
                    "batch://file",
                    FileEvent {
                        job: shared.job,
                        index,
                        status: status.to_string(),
                        message: message.to_string(),
                    },
                );
            };

            if skip && out_path.exists() {
                emit("skipped", "已存在译文，跳过");
                shared.done.fetch_add(1, Ordering::Relaxed);
                let _ = app.emit(
                    "batch://progress",
                    ProgressEvent {
                        job: shared.job,
                        done: shared.done.load(Ordering::Relaxed),
                        total,
                    },
                );
                return;
            }

            emit("running", "");

            let src = match crate::store::atomic::read_text(&path) {
                Ok(t) => t,
                Err(e) => {
                    emit("failed", &format!("读取失败: {e}"));
                    shared.done.fetch_add(1, Ordering::Relaxed);
                    return;
                }
            };

            let tf = |chunk: String| {
                let target = target.clone();
                let system = system.clone();
                let from = from.clone();
                let to = to.clone();
                let token = shared.cancel.clone();
                async move {
                    let mut last = String::new();
                    for attempt in 0..=retry {
                        if token.is_cancelled() {
                            return Err("已取消".to_string());
                        }
                        match providers::translate_one(
                            &target,
                            TranslateOne {
                                text: &chunk,
                                from: &from,
                                to: &to,
                                system: &system,
                                max_tokens,
                            },
                        )
                        .await
                        {
                            Ok(v) => return Ok(v),
                            Err(e) => {
                                last = e;
                                if attempt < retry {
                                    tokio::time::sleep(std::time::Duration::from_millis(
                                        500 * (attempt as u64 + 1),
                                    ))
                                    .await;
                                }
                            }
                        }
                    }
                    Err(last)
                }
            };

            let mut cache = HashMap::new();
            let hooks = Hooks::default();
            let result =
                preserve::preserve_translate(&src, tf, &mut cache, &hooks, Some(&shared.cancel))
                    .await;

            match result {
                Ok(outcome) => match crate::store::atomic::write_atomic(&out_path, &outcome.text) {
                    Ok(()) => {
                        let (a, b) = preserve::segment_counts(&src, &outcome.text);
                        if a == b {
                            emit("done", "");
                        } else {
                            emit("warn", &format!("段落数 {a}→{b}"));
                        }
                    }
                    Err(e) => emit("failed", &format!("写入失败: {e}")),
                },
                Err(preserve::PreserveError::Cancelled) => emit("pending", "已停止"),
                Err(preserve::PreserveError::Failed(e)) => emit("failed", &e),
            }

            shared.done.fetch_add(1, Ordering::Relaxed);
            let _ = app.emit(
                "batch://progress",
                ProgressEvent {
                    job: shared.job,
                    done: shared.done.load(Ordering::Relaxed),
                    total,
                },
            );
        }));
    }

    for h in handles {
        let _ = h.await;
    }

    let rows = shared.rows_snapshot();
    let (report_path, summary) = write_report(&rows);
    logging::info(&format!("批量结束 job={} {summary}", shared.job));
    let _ = app.emit(
        "batch://report",
        ReportEvent {
            job: shared.job,
            path: report_path.clone(),
            summary: summary.clone(),
        },
    );
    Ok((report_path, summary))
}

fn write_report(rows: &[BatchRow]) -> (String, String) {
    let count = |s: &str| rows.iter().filter(|r| r.status == s).count();
    let done = count("done");
    let warn = count("warn");
    let failed = count("failed");
    let skipped = count("skipped");
    let pending = count("pending");

    let summary = format!(
        "完成 {done} / 结构异常 {warn} / 失败 {failed} / 跳过 {skipped} / 未处理 {pending}"
    );

    let mut body = String::new();
    body.push_str("翻译报告\n");
    body.push_str(&format!(
        "生成时间: {}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
    ));
    body.push_str(&format!("文件总数: {}\n", rows.len()));
    body.push_str(&format!("结果汇总: {summary}\n\n"));
    body.push_str("明细（状态 | 字符数 | 文件 | 备注）\n");
    body.push_str(&"-".repeat(72));
    body.push('\n');

    for r in rows {
        body.push_str(&format!(
            "{:<8} {:>7}  {}  {}\n",
            match r.status.as_str() {
                "done" => "完成",
                "warn" => "结构异常",
                "failed" => "失败",
                "skipped" => "跳过",
                _ => "未处理",
            },
            r.chars,
            r.path,
            r.message
        ));
    }

    let name = format!(
        "翻译报告_{}.txt",
        chrono::Local::now().format("%Y%m%d_%H%M%S")
    );
    let path = crate::paths::desktop_dir().join(name);
    let path_str = path.to_string_lossy().to_string();
    if let Err(e) = crate::store::atomic::write_atomic(&path, &body) {
        logging::error(&format!("写报告失败: {e}"));
    }
    (path_str, summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates_tokens() {
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("中文"), 2);
        assert!(estimate_tokens("hello 世界") >= 3);
    }

    #[test]
    fn filters_by_extension() {
        assert!(is_text_file(Path::new("a.MD")));
        assert!(is_text_file(Path::new("a.txt")));
        assert!(!is_text_file(Path::new("a.png")));
    }
}
