//! 批量翻译流水线：目录递归收集 → 逐文件分块翻译 → 桌面报告。
//! 计费类专用 API 按官方 QPS 钳制并行（百度 10，其余 1），LLM 类按用户设置并行。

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

/// 输出位置与命名：dir 为空表示写回源文件旁边
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct OutOptions {
    pub dir: String,
    /// 文件名后缀，空 = 默认「-目标语言翻译」
    pub suffix: String,
    /// 指定了 dir 时是否保留相对源根的目录结构
    pub keep_tree: bool,
}

impl OutOptions {
    pub fn suffix_for(&self, to: &str) -> String {
        let custom = self.suffix.trim();
        if custom.is_empty() {
            format!("-{}翻译", lang::for_filename(to))
        } else {
            custom.to_string()
        }
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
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
    #[serde(default)]
    pub out: OutOptions,
    /// 空 = 内置白名单
    #[serde(default)]
    pub exts: Vec<String>,
    /// 命中任一路径段的目录名/文件名直接跳过
    #[serde(default)]
    pub excludes: Vec<String>,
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
    /// 按当前输出设置算出来的译文落点，用于扫描时预检
    pub out_path: String,
    /// 落点已存在（会被「跳过已存在的译文」跳过）
    pub out_exists: bool,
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
    /// 后端 collect 会对路径排序去重，索引不一定与前端列表同序，给前端按路径匹配用
    pub path: String,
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

/// 仍在运行的最大 job 号（重开页面时恢复视图用）
pub fn active_job() -> Option<u64> {
    registry().lock().ok()?.keys().max().copied()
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

/// 递归收集文本文件（默认扩展名、不排除任何目录），保留给只关心路径的调用方
pub fn collect(inputs: &[String]) -> Vec<PathBuf> {
    collect_opts(inputs, &[], &[])
        .into_iter()
        .map(|s| s.path)
        .collect()
}

/// 收集结果：文件路径 + 它所属的输入根目录（保留目录结构时用来算相对路径）
#[derive(Clone, Debug)]
pub struct Scanned {
    pub path: PathBuf,
    pub root: PathBuf,
}

/// 递归收集文本文件；exts 为空用内置白名单，excludes 命中任一路径段（目录名/文件名）即跳过
pub fn collect_opts(inputs: &[String], exts: &[String], excludes: &[String]) -> Vec<Scanned> {
    let exts: Vec<String> = if exts.is_empty() {
        TEXT_EXTS.iter().map(|e| (*e).to_string()).collect()
    } else {
        exts.iter()
            .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect()
    };
    let excludes: Vec<String> = excludes
        .iter()
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| !e.is_empty())
        .collect();

    let mut out = Vec::new();
    for input in inputs {
        let p = PathBuf::from(input);
        if p.is_dir() {
            let root = p.clone();
            let mut stack = vec![p];
            while let Some(dir) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for e in entries.flatten() {
                    let path = e.path();
                    if is_excluded(&path, &excludes) {
                        continue;
                    }
                    if path.is_dir() {
                        stack.push(path);
                    } else if has_ext(&path, &exts) {
                        out.push(Scanned {
                            path,
                            root: root.clone(),
                        });
                    }
                }
            }
        } else if p.is_file() && has_ext(&p, &exts) {
            let root = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
            out.push(Scanned { path: p, root });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out.dedup_by(|a, b| a.path == b.path);
    out
}

fn is_excluded(p: &Path, excludes: &[String]) -> bool {
    if excludes.is_empty() {
        return false;
    }
    p.components().any(|c| {
        let name = c.as_os_str().to_string_lossy().to_ascii_lowercase();
        excludes.iter().any(|x| *x == name)
    })
}

/// 扩展名比较：两边都去掉前导点并忽略大小写，调用方传 ".MD" 也认
fn has_ext(p: &Path, exts: &[String]) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            exts.iter()
                .any(|x| x.trim().trim_start_matches('.').eq_ignore_ascii_case(e))
        })
        .unwrap_or(false)
}

#[allow(dead_code)]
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

/// 译文落点：dir 为空 → 源文件同目录；否则按 keep_tree 补上相对源根的目录
pub fn out_path_for(src: &Path, root: &Path, out: &OutOptions, to: &str) -> PathBuf {
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = src
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let name = format!(
        "{stem}{}{}",
        out.suffix_for(to),
        if ext.is_empty() {
            String::new()
        } else {
            format!(".{ext}")
        }
    );

    let dir = out.dir.trim();
    if dir.is_empty() {
        return src.with_file_name(name);
    }
    let base = PathBuf::from(dir);
    if !out.keep_tree {
        return base.join(name);
    }
    let rel = src
        .parent()
        .and_then(|p| p.strip_prefix(root).ok())
        .unwrap_or(Path::new(""));
    base.join(rel).join(name)
}

pub fn entries_of(items: &[Scanned], out: &OutOptions, to: &str) -> Vec<FileEntry> {
    items
        .iter()
        .map(|it| {
            let text = crate::store::atomic::read_text(&it.path).unwrap_or_default();
            let target = out_path_for(&it.path, &it.root, out, to);
            FileEntry {
                path: it.path.to_string_lossy().to_string(),
                name: it
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                chars: text.chars().count(),
                tokens: estimate_tokens(&text),
                out_path: target.to_string_lossy().to_string(),
                out_exists: target.exists(),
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
    // 批量期间不让剪贴板自动翻译插队：既避免抢同一个密钥的 QPS，
    // 也避免两路同时往界面上写结果
    let _busy = crate::jobs::BusyGuard::acquire();

    let target = providers::resolve(&cfg, &req.backend)?;
    let from = lang::normalize(&req.from);
    let to = lang::normalize(&req.to);

    let system = prompt::system_for(&from, &to, &req.system);

    let items = collect_opts(&req.paths, &req.exts, &req.excludes);
    if items.is_empty() {
        return Err("没有找到可翻译的文本文件".into());
    }

    let rows: Vec<BatchRow> = items
        .iter()
        .map(|it| {
            let text = crate::store::atomic::read_text(&it.path).unwrap_or_default();
            BatchRow {
                path: it.path.to_string_lossy().to_string(),
                name: it
                    .path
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

    // 计费 API 按官方 QPS 钳制并行：百度 10，其余专用 API 1；LLM 按用户设置
    let parallel = req
        .parallel
        .max(1)
        .min(target.kind.max_parallel() as u32) as usize;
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
        let out = req.out.clone();
        let path = items[index].path.clone();
        let root = items[index].root.clone();
        let retry = req.retry;
        let max_tokens = req.max_tokens;
        let skip = req.skip_existing;
        let to_name = to.clone();

        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire().await;
            if shared.cancel.is_cancelled() {
                return;
            }
            wait_while_paused(&shared).await;

            let out_path = out_path_for(&path, &root, &out, &to_name);

            let emit = |status: &str, message: &str| {
                shared.set_row(index, status, message);
                let _ = app.emit(
                    "batch://file",
                    FileEvent {
                        job: shared.job,
                        index,
                        path: path.to_string_lossy().to_string(),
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

    #[test]
    fn custom_extensions_override_default() {
        let exts = vec!["rst".to_string(), ".MD".to_string()];
        assert!(has_ext(Path::new("a.rst"), &exts));
        assert!(has_ext(Path::new("a.md"), &exts));
        assert!(!has_ext(Path::new("a.txt"), &exts));
    }

    #[test]
    fn excludes_match_any_segment() {
        let ex = vec!["node_modules".to_string(), ".git".to_string()];
        assert!(is_excluded(Path::new("d:/p/node_modules/a.md"), &ex));
        assert!(is_excluded(Path::new("d:/p/.git/config.md"), &ex));
        assert!(!is_excluded(Path::new("d:/p/src/a.md"), &ex));
        assert!(!is_excluded(Path::new("d:/p/a.md"), &[]));
    }

    #[test]
    fn output_path_follows_options() {
        let src = Path::new("d:/book/ch1/a.md");
        let root = Path::new("d:/book");

        // 默认：写回源文件旁边
        let same = out_path_for(src, root, &OutOptions::default(), "中文");
        assert_eq!(same, Path::new("d:/book/ch1/a-中文翻译.md"));

        // 指定目录且不保留结构：平铺
        let flat = OutOptions {
            dir: "e:/out".into(),
            suffix: String::new(),
            keep_tree: false,
        };
        assert_eq!(
            out_path_for(src, root, &flat, "英文"),
            Path::new("e:/out/a-英文翻译.md")
        );

        // 保留结构 + 自定义后缀
        let tree = OutOptions {
            dir: "e:/out".into(),
            suffix: "_en".into(),
            keep_tree: true,
        };
        assert_eq!(
            out_path_for(src, root, &tree, "英文"),
            Path::new("e:/out/ch1/a_en.md")
        );
    }
}
