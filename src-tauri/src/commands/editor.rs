use crate::providers::{self, TranslateOne};
use crate::state::AppState;
use crate::store::atomic;
use crate::text::{lang, prompt, segment};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::State;

#[derive(Serialize, Clone, Debug)]
pub struct Segment {
    pub index: usize,
    pub src: String,
    pub dst: String,
    pub status: String,
    pub message: String,
}

#[derive(Serialize)]
pub struct PairRead {
    pub src: String,
    pub dst: String,
    pub by_sentence: bool,
}

/// 读一个或两个文件：单个当原文，两个时第二个作为译文（用于配对校对）
#[tauri::command]
pub fn editor_read(paths: Vec<String>) -> Result<PairRead, String> {
    if paths.is_empty() {
        return Err("没有选择文件".into());
    }
    let src = atomic::read_text(Path::new(&paths[0])).map_err(|e| e.to_string())?;
    let dst = if paths.len() > 1 {
        atomic::read_text(Path::new(&paths[1])).map_err(|e| e.to_string())?
    } else {
        String::new()
    };
    let by_sentence = segment::default_by_sentence(Some(&paths[0]), &src);
    Ok(PairRead {
        src,
        dst,
        by_sentence,
    })
}

#[tauri::command]
pub fn editor_segment(src: String, dst: String, by_sentence: bool) -> Vec<Segment> {
    let src_parts = segment::chunk(&src, by_sentence);
    let dst_parts = segment::chunk(&dst, by_sentence);
    let n = src_parts.len().max(dst_parts.len());
    (0..n)
        .map(|i| Segment {
            index: i,
            src: src_parts.get(i).cloned().unwrap_or_default(),
            dst: dst_parts.get(i).cloned().unwrap_or_default(),
            status: "idle".into(),
            message: String::new(),
        })
        .collect()
}

#[derive(Deserialize, Clone, Debug)]
pub struct OneReq {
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
}

fn default_max_tokens() -> u32 {
    4096
}

/// 逐段翻译（正译 / 反译都在前端交换 from/to 后调用这里）
#[tauri::command]
pub async fn editor_translate_one(
    state: State<'_, AppState>,
    req: OneReq,
) -> Result<String, String> {
    let cfg = state.config();
    let target = providers::resolve(&cfg, &req.backend)?;
    let from = lang::normalize(&req.from);
    let to = lang::normalize(&req.to);
    // 「自动检测」只能当源语言：目标语言为 auto 时后端不认（彩云会拼出 zh2auto），
    // 大模型也会退化成「翻译回其源语言」，等于不遵循目标语言设置
    if to == lang::AUTO_LANG {
        return Err("目标语言不能是「自动检测」，请先把语言方向设成具体语言".into());
    }
    let system = prompt::system_for(&from, &to, &req.system);

    let mut last = String::new();
    for attempt in 0..=req.retry {
        match providers::translate_one(
            &target,
            TranslateOne {
                text: &req.text,
                from: &from,
                to: &to,
                system: &system,
                max_tokens: req.max_tokens,
            },
        )
        .await
        {
            Ok(v) => return Ok(prompt::strip_fences(&v)),
            Err(e) => {
                last = e;
                if attempt < req.retry {
                    tokio::time::sleep(std::time::Duration::from_millis(
                        400 * (attempt as u64 + 1),
                    ))
                    .await;
                }
            }
        }
    }
    Err(last)
}

#[derive(Deserialize)]
pub struct ExportSegment {
    pub src: String,
    pub dst: String,
}

/// 导出：优先导出译文列；若整篇都没有译文则导出原文
#[tauri::command]
pub fn editor_export(path: String, segments: Vec<ExportSegment>) -> Result<(), String> {
    let has_dst = segments.iter().any(|s| !s.dst.trim().is_empty());
    let body = segments
        .iter()
        .map(|s| {
            if has_dst {
                s.dst.clone()
            } else {
                s.src.clone()
            }
        })
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    atomic::write_atomic(Path::new(&path), &body).map_err(|e| format!("写入失败: {e}"))
}
