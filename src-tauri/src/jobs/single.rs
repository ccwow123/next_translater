//! 单文件翻译流水线：块级流式 + 断点续传 + 段落数校验。

use crate::logging;
use crate::providers::{self, sign::sha256_hex, TranslateOne};
use crate::store::schema::AppConfig;
use crate::text::preserve::{self, Hooks, PreserveError};
use crate::text::{lang, prompt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

#[derive(Deserialize, Clone, Debug)]
pub struct TranslateReq {
    pub text: String,
    pub backend: String,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub system: String,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    #[serde(default)]
    pub retry: u32,
    #[serde(default)]
    pub export_path: Option<String>,
    #[serde(default)]
    pub resume: bool,
}

fn default_max_tokens() -> u32 {
    4096
}

#[derive(Serialize, Clone, Debug)]
pub struct ProgressPayload {
    pub job: u64,
    pub done: usize,
    pub total: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct BlockPayload {
    pub job: u64,
    pub index: usize,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct DonePayload {
    pub job: u64,
    pub text: String,
    pub warnings: Vec<String>,
    pub export_path: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ErrorPayload {
    pub job: u64,
    pub message: String,
}

#[derive(Serialize, Deserialize, Default)]
struct ProgressFile {
    version: u32,
    text_hash: String,
    ctx: String,
    cache: HashMap<String, String>,
}

pub fn progress_path(export: &Path) -> PathBuf {
    let mut s = export.as_os_str().to_os_string();
    s.push(".progress.json");
    PathBuf::from(s)
}

fn load_progress(path: &Path, text_hash: &str, ctx: &str) -> HashMap<usize, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    let Ok(pf) = serde_json::from_str::<ProgressFile>(&text) else {
        return HashMap::new();
    };
    if pf.text_hash != text_hash || pf.ctx != ctx {
        return HashMap::new();
    }
    pf.cache
        .into_iter()
        .filter_map(|(k, v)| k.parse::<usize>().ok().map(|i| (i, v)))
        .collect()
}

fn save_progress(path: &Path, text_hash: &str, ctx: &str, cache: &HashMap<usize, String>) {
    let pf = ProgressFile {
        version: 1,
        text_hash: text_hash.to_string(),
        ctx: ctx.to_string(),
        cache: cache
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    };
    if let Ok(text) = serde_json::to_string(&pf) {
        let _ = crate::store::atomic::write_atomic(path, &text);
    }
}

/// 跑一次完整翻译，事件在过程中实时发出；返回值同步给前端兜底
pub async fn run(
    app: AppHandle,
    job: u64,
    cfg: &AppConfig,
    req: TranslateReq,
    token: CancellationToken,
) -> Result<DonePayload, String> {
    let target = providers::resolve(cfg, &req.backend)?;
    let from = lang::normalize(&req.from);
    let to = lang::normalize(&req.to);

    let system = if req.system.trim().is_empty() {
        prompt::build_system_prompt(&from, &to)
    } else {
        req.system.clone()
    };

    let export = req.export_path.as_ref().map(PathBuf::from);
    let text_hash = sha256_hex(req.text.as_bytes());
    let ctx = format!(
        "{}|{}|{}|{}|{}",
        req.backend, from, to, req.max_tokens, target.label
    );
    let ppath = export.as_ref().map(|p| progress_path(p));

    let mut cache: HashMap<usize, String> = HashMap::new();
    if req.resume {
        if let Some(p) = &ppath {
            cache = load_progress(p, &text_hash, &ctx);
            if !cache.is_empty() {
                logging::info(&format!("断点续传命中 {} 块: {}", cache.len(), p.display()));
            }
        }
    }

    logging::info(&format!(
        "开始翻译 job={job} backend={} {}字 {}->{}",
        target.label,
        req.text.chars().count(),
        from,
        to
    ));

    let app_progress = app.clone();
    let on_progress = move |done: usize, total: usize| {
        let _ = app_progress.emit("translate://progress", ProgressPayload { job, done, total });
    };

    let app_block = app.clone();
    let on_block = move |index: usize, text: &str| {
        let _ = app_block.emit(
            "translate://block",
            BlockPayload {
                job,
                index,
                text: text.to_string(),
            },
        );
    };

    // 每 2 秒落一次断点，频次不高但足以兜住意外关闭
    let last_save = Mutex::new(Instant::now());
    let on_flush = |snapshot: &HashMap<usize, String>| {
        if let (Some(p), Ok(mut last)) = (&ppath, last_save.lock()) {
            if last.elapsed().as_secs() >= 2 {
                *last = Instant::now();
                save_progress(p, &text_hash, &ctx, snapshot);
            }
        }
    };

    let hooks = Hooks {
        on_progress: Some(&on_progress),
        on_block: Some(&on_block),
        on_flush: Some(&on_flush),
    };

    let retry = req.retry;
    let max_tokens = req.max_tokens;
    let translate_fn = |chunk: String| {
        let token = token.clone();
        let system = system.clone();
        let target = target.clone();
        let from = from.clone();
        let to = to.clone();
        async move {
            let mut last_err = String::new();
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
                        last_err = e;
                        if attempt < retry {
                            logging::warn(&format!(
                                "第 {} 次翻译失败，准备重试: {}",
                                attempt + 1,
                                last_err
                            ));
                            tokio::time::sleep(std::time::Duration::from_millis(
                                400 * (attempt as u64 + 1),
                            ))
                            .await;
                        }
                    }
                }
            }
            Err(last_err)
        }
    };

    let result =
        preserve::preserve_translate(&req.text, translate_fn, &mut cache, &hooks, Some(&token)).await;

    let outcome = match result {
        Ok(o) => o,
        Err(PreserveError::Cancelled) => {
            if let Some(p) = &ppath {
                save_progress(p, &text_hash, &ctx, &cache);
            }
            logging::info(&format!("翻译已取消 job={job}"));
            return Err("已取消".into());
        }
        Err(PreserveError::Failed(e)) => {
            if let Some(p) = &ppath {
                save_progress(p, &text_hash, &ctx, &cache);
            }
            logging::error(&format!("翻译失败 job={job}: {e}"));
            return Err(e);
        }
    };

    let mut warnings = Vec::new();
    let (src_n, dst_n) = preserve::segment_counts(&req.text, &outcome.text);
    if src_n != dst_n {
        warnings.push(format!(
            "段落数不一致：原文 {src_n} 段，译文 {dst_n} 段，AI 可能吞段，请核对"
        ));
        logging::warn(&format!("job={job} 段落数不一致 {src_n} -> {dst_n}"));
    }
    if outcome.reused > 0 {
        logging::info(&format!("job={job} 复用断点译文 {} 块", outcome.reused));
    }

    if let (Some(path), Some(p)) = (&export, &ppath) {
        crate::store::atomic::write_atomic(path, &outcome.text)
            .map_err(|e| format!("写入导出文件失败: {e}"))?;
        let _ = std::fs::remove_file(p);
        logging::info(&format!(
            "已导出 {} 字到 {}",
            outcome.text.chars().count(),
            path.display()
        ));
    }

    logging::info(&format!("翻译完成 job={job}"));
    Ok(DonePayload {
        job,
        text: outcome.text,
        warnings,
        export_path: export.map(|p| p.to_string_lossy().to_string()),
    })
}
