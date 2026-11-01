//! 保持 Markdown 排版的块级翻译。逐行等价移植自旧版 `core/preserve.py`，
//! 分块结果由 `tests/fixtures/preserve/*.golden.json`（旧 Python 生成）逐字节校验。

use std::collections::HashMap;
use std::sync::OnceLock;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Code(String),
    Blank,
    Hr(String),
    /// (前缀, 正文)
    Heading(String, String),
    Quote(String, String),
    List(String, String),
    Table(String),
    Text(String),
}

#[derive(Debug, thiserror::Error)]
pub enum PreserveError {
    #[error("已取消")]
    Cancelled,
    #[error("{0}")]
    Failed(String),
}

fn re_hr() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"^(\s*)(-{3,}|\*{3,}|_{3,})\s*$").unwrap())
}

fn re_heading() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"^(\s*#{1,6}\s+)(.*)$").unwrap())
}

fn re_quote() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"^(\s*>\s?)(.*)$").unwrap())
}

fn re_list() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"^(\s*(?:[-*+]|\d+[.)])\s+)(.*)$").unwrap())
}

/// 按行切块：code / blank / hr / heading / quote / list / table / text
pub fn split_blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut blocks = Vec::with_capacity(lines.len());
    let mut in_code = false;
    let mut code_buf: Vec<&str> = Vec::new();

    for line in lines {
        let stripped = line.trim();

        if stripped.starts_with("```") || stripped.starts_with("~~~") {
            if in_code {
                code_buf.push(line);
                blocks.push(Block::Code(code_buf.join("\n")));
                code_buf.clear();
                in_code = false;
            } else {
                in_code = true;
                code_buf.push(line);
            }
            continue;
        }

        if in_code {
            code_buf.push(line);
            continue;
        }

        if stripped.is_empty() {
            blocks.push(Block::Blank);
            continue;
        }

        if let Some(c) = re_hr().captures(line) {
            let _ = c;
            blocks.push(Block::Hr(line.to_string()));
            continue;
        }

        if let Some(c) = re_heading().captures(line) {
            blocks.push(Block::Heading(
                c.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
                c.get(2).map(|m| m.as_str()).unwrap_or("").to_string(),
            ));
            continue;
        }

        if let Some(c) = re_quote().captures(line) {
            blocks.push(Block::Quote(
                c.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
                c.get(2).map(|m| m.as_str()).unwrap_or("").to_string(),
            ));
            continue;
        }

        if let Some(c) = re_list().captures(line) {
            blocks.push(Block::List(
                c.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
                c.get(2).map(|m| m.as_str()).unwrap_or("").to_string(),
            ));
            continue;
        }

        if line.trim_start().starts_with('|') && line.matches('|').count() >= 2 {
            blocks.push(Block::Table(line.to_string()));
            continue;
        }

        blocks.push(Block::Text(line.to_string()));
    }

    if in_code && !code_buf.is_empty() {
        blocks.push(Block::Code(code_buf.join("\n")));
    }

    blocks
}

/// 把连续的 text 块合并成段落，其余原样保留（保住段落上下文，避免 AI 断句）
pub fn merge_paragraphs(blocks: Vec<Block>) -> Vec<Block> {
    let mut merged = Vec::with_capacity(blocks.len());
    let mut buf: Vec<String> = Vec::new();

    for b in blocks {
        match b {
            Block::Text(t) => buf.push(t),
            other => {
                if !buf.is_empty() {
                    merged.push(Block::Text(buf.join("\n")));
                    buf.clear();
                }
                merged.push(other);
            }
        }
    }
    if !buf.is_empty() {
        merged.push(Block::Text(buf.join("\n")));
    }
    merged
}

/// 原文 / 译文的可见结构块数量，用于发现 AI 吞段
pub fn segment_count(text: &str) -> usize {
    merge_paragraphs(split_blocks(text))
        .iter()
        .filter(|b| !matches!(b, Block::Blank))
        .count()
}

pub fn segment_counts(src: &str, dst: &str) -> (usize, usize) {
    (segment_count(src), segment_count(dst))
}

pub struct Hooks<'a> {
    /// 每块开始前回调（done, total）
    pub on_progress: Option<&'a (dyn Fn(usize, usize) + Sync)>,
    /// 每块译完后回调（index, text），含缓存命中
    pub on_block: Option<&'a (dyn Fn(usize, &str) + Sync)>,
    /// 每块译完后回调当前缓存快照，供上层决定何时落盘
    pub on_flush: Option<&'a (dyn Fn(&HashMap<usize, String>) + Sync)>,
}

impl Default for Hooks<'_> {
    fn default() -> Self {
        Self {
            on_progress: None,
            on_block: None,
            on_flush: None,
        }
    }
}

pub struct Outcome {
    pub text: String,
    /// 命中断点缓存的块数
    pub reused: usize,
}

fn is_table_separator(cell: &str) -> bool {
    let t = cell.trim();
    !t.is_empty() && t.chars().all(|c| c == '-' || c == ':' || c == ' ')
}

/// 逐块翻译。cache 命中则跳过该块；取消只在块边界生效，保证不会写出半块译文。
pub async fn translate_blocks<F, Fut>(
    blocks: Vec<Block>,
    tf: F,
    cache: &mut HashMap<usize, String>,
    hooks: &Hooks<'_>,
    cancel: Option<&CancellationToken>,
) -> Result<Outcome, PreserveError>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<String, String>>,
{
    let total = blocks.len();
    let mut out: Vec<String> = Vec::with_capacity(total);
    let mut reused = 0usize;

    for (i, block) in blocks.into_iter().enumerate() {
        if let Some(c) = cancel {
            if c.is_cancelled() {
                return Err(PreserveError::Cancelled);
            }
        }
        if let Some(cb) = hooks.on_progress {
            cb(i, total);
        }

        if let Some(hit) = cache.get(&i).cloned() {
            reused += 1;
            if let Some(cb) = hooks.on_block {
                cb(i, &hit);
            }
            out.push(hit);
            continue;
        }

        let translated = match block {
            Block::Code(s) => s,
            Block::Blank => String::new(),
            Block::Hr(s) => s,
            Block::Table(row) => {
                let mut cells = Vec::new();
                for cell in row.split('|') {
                    if cell.trim().is_empty() {
                        cells.push(cell.to_string());
                    } else if is_table_separator(cell) {
                        cells.push(cell.to_string());
                    } else {
                        let v = tf(cell.to_string()).await.map_err(PreserveError::Failed)?;
                        cells.push(v);
                    }
                }
                cells.join("|")
            }
            Block::Heading(p, t) | Block::Quote(p, t) | Block::List(p, t) => {
                let v = tf(t).await.map_err(PreserveError::Failed)?;
                format!("{p}{v}")
            }
            Block::Text(t) => tf(t).await.map_err(PreserveError::Failed)?,
        };

        cache.insert(i, translated.clone());
        if let Some(cb) = hooks.on_block {
            cb(i, &translated);
        }
        if let Some(cb) = hooks.on_flush {
            cb(cache);
        }
        out.push(translated);
    }

    if let Some(cb) = hooks.on_progress {
        cb(total, total);
    }

    Ok(Outcome {
        text: out.join("\n"),
        reused,
    })
}

pub async fn preserve_translate<F, Fut>(
    text: &str,
    tf: F,
    cache: &mut HashMap<usize, String>,
    hooks: &Hooks<'_>,
    cancel: Option<&CancellationToken>,
) -> Result<Outcome, PreserveError>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<String, String>>,
{
    let blocks = merge_paragraphs(split_blocks(text));
    translate_blocks(blocks, tf, cache, hooks, cancel).await
}

// ── 黄金向量校验 ─────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn shape(blocks: &[Block]) -> Vec<(String, Vec<String>)> {
        blocks
            .iter()
            .map(|b| match b {
                Block::Code(s) => ("code".to_string(), vec![s.clone()]),
                Block::Blank => ("blank".to_string(), vec![]),
                Block::Hr(s) => ("hr".to_string(), vec![s.clone()]),
                Block::Heading(p, t) => ("heading".to_string(), vec![p.clone(), t.clone()]),
                Block::Quote(p, t) => ("quote".to_string(), vec![p.clone(), t.clone()]),
                Block::List(p, t) => ("list".to_string(), vec![p.clone(), t.clone()]),
                Block::Table(s) => ("table".to_string(), vec![s.clone()]),
                Block::Text(s) => ("text".to_string(), vec![s.clone()]),
            })
            .collect()
    }

    fn from_json(v: &Value) -> Vec<(String, Vec<String>)> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|item| {
                let kind = item["kind"].as_str().unwrap().to_string();
                let parts = item["parts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p.as_str().unwrap().to_string())
                    .collect();
                (kind, parts)
            })
            .collect()
    }

    #[test]
    fn matches_python_golden() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("preserve");
        let mut checked = 0;

        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if !path.to_string_lossy().ends_with(".golden.json") {
                continue;
            }
            let text_path = std::path::PathBuf::from(
                path.to_string_lossy().trim_end_matches(".golden.json"),
            );
            let text = crate::store::atomic::read_text(&text_path).unwrap();
            let golden: Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();

            assert_eq!(
                shape(&split_blocks(&text)),
                from_json(&golden["blocks"]),
                "split_blocks 不一致: {}",
                text_path.display()
            );
            assert_eq!(
                shape(&merge_paragraphs(split_blocks(&text))),
                from_json(&golden["merged"]),
                "merge_paragraphs 不一致: {}",
                text_path.display()
            );
            assert_eq!(
                segment_count(&text) as u64,
                golden["count"].as_u64().unwrap(),
                "segment_count 不一致: {}",
                text_path.display()
            );
            checked += 1;
        }

        assert!(checked >= 4, "黄金向量数量异常: {checked}");
    }

    #[test]
    fn counts_dropped_segments() {
        let src = "# 标题\n\n第一段\n\n第二段";
        let dst = "# 标题\n\n第一段";
        let (a, b) = segment_counts(src, dst);
        assert_eq!(a, 3);
        assert_eq!(b, 2);
    }
}
