//! 双向编辑器的分段算法：段落 / 句子两种粒度。移植自旧版 `ui/editor.py:204-266`。

use std::sync::OnceLock;

const ABBR: [&str; 27] = [
    "mr", "mrs", "ms", "miss", "dr", "prof", "sr", "jr", "st", "vs", "etc", "inc", "ltd", "co",
    "corp", "no", "vol", "fig", "e.g", "i.e", "eg", "ie", "dept", "appx", "par", "apt", "mm",
];

fn re_para() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"\n\s*\n").unwrap())
}

fn re_newline() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"\s*\n\s*").unwrap())
}

fn re_tail() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"([A-Za-z][A-Za-z.'\u{2019}]*)\s*$").unwrap())
}

fn re_has_word() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"[\w\u{4e00}-\u{9fff}]").unwrap())
}

fn re_list_marker() -> &'static regex::Regex {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"^\s*(?:[-*+]|\d+[.)])\s+").unwrap())
}

pub fn split_paragraphs(text: &str) -> Vec<String> {
    re_para()
        .split(text)
        .map(|p| p.trim_matches('\n').to_string())
        .filter(|p| !p.trim().is_empty())
        .collect()
}

fn is_abbrev_tail(piece: &str) -> bool {
    let Some(cap) = re_tail().captures(piece) else {
        return false;
    };
    let token = cap.get(1).map(|m| m.as_str()).unwrap_or("");
    let base = token.trim_end_matches('.');
    if ABBR.contains(&base.to_lowercase().as_str()) {
        return true;
    }
    let parts: Vec<&str> = base.split('.').filter(|p| !p.is_empty()).collect();
    parts.len() > 1
        && parts
            .iter()
            .all(|p| p.chars().all(|c| c.is_alphabetic()) && p.chars().count() <= 4)
        && base.chars().all(|c| !c.is_alphabetic() || c.is_uppercase())
}

const BREAK: char = '\u{1}';

/// 切句：中文宽标点无条件断，ASCII 的 .!? 需「空格 + 大写/数字/引号」才断
pub fn sentence_pieces(text: &str) -> Vec<String> {
    let flat = re_newline().replace_all(text, " ");
    let s = flat.trim();
    if s.is_empty() {
        return Vec::new();
    }

    let chars: Vec<char> = s.chars().collect();
    let mut marked = String::with_capacity(s.len() + 16);
    for (i, c) in chars.iter().enumerate() {
        marked.push(*c);
        if matches!(c, '。' | '？' | '！' | '…') {
            marked.push(BREAK);
            continue;
        }
        if matches!(c, '.' | '!' | '?') {
            // 需要「后随一个空格 + 大写/数字/括号」，避免拆 3.14
            let next = chars.get(i + 1);
            let after = chars.get(i + 2);
            if next == Some(&' ') {
                if let Some(a) = after {
                    if a.is_ascii_uppercase()
                        || a.is_ascii_digit()
                        || matches!(a, '（' | '(' | '【')
                    {
                        marked.push(BREAK);
                    }
                }
            }
        }
    }

    let mut out: Vec<String> = Vec::new();
    for piece in marked.split(BREAK) {
        let p = piece.trim();
        if p.is_empty() {
            continue;
        }
        let has_word = re_has_word().is_match(p);
        if !has_word {
            // 纯标点碎片并入上一句（处理 ！？ 连用、... 等）
            if let Some(last) = out.last_mut() {
                last.push_str(p);
            } else {
                out.push(p.to_string());
            }
        } else if !out.is_empty() && is_abbrev_tail(out.last().unwrap()) {
            let last = out.last_mut().unwrap();
            last.push(' ');
            last.push_str(p);
        } else {
            out.push(p.to_string());
        }
    }
    out
}

/// 按粒度切分：段落或句子
pub fn chunk(text: &str, by_sentence: bool) -> Vec<String> {
    let paras = split_paragraphs(text);
    if !by_sentence {
        return paras;
    }
    paras
        .iter()
        .flat_map(|p| sentence_pieces(p))
        .collect()
}

/// 内容是否带 Markdown 结构特征（决定默认分段粒度）
pub fn looks_like_markdown(text: &str) -> bool {
    text.lines().take(40).any(|line| {
        let l = line.trim();
        l.starts_with('#')
            || l.starts_with("```")
            || l.starts_with('>')
            || l.starts_with('|')
            || re_list_marker().is_match(l)
    })
}

/// 智能默认：.md 文件或带 Markdown 结构 → 按段落，普通文段 → 按句子
pub fn default_by_sentence(path: Option<&str>, text: &str) -> bool {
    if let Some(p) = path {
        let lower = p.to_lowercase();
        if lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".mdown") {
            return false;
        }
    }
    !looks_like_markdown(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_paragraphs() {
        let text = "第一段\n第一行\n\n第二段\n\n\n第三段";
        assert_eq!(split_paragraphs(text), vec!["第一段\n第一行", "第二段", "第三段"]);
    }

    #[test]
    fn splits_cjk_sentences() {
        let pieces = sentence_pieces("他走了。她来了！你呢？");
        assert_eq!(pieces.len(), 3);
        assert_eq!(pieces[0], "他走了。");
    }

    #[test]
    fn keeps_decimals_together() {
        let pieces = sentence_pieces("Pi is 3.14 and that is it. Then stop.");
        assert_eq!(pieces.len(), 2, "{pieces:?}");
    }

    #[test]
    fn merges_abbreviation() {
        let pieces = sentence_pieces("Dr. Smith arrived. He sat down.");
        assert_eq!(pieces.len(), 2, "{pieces:?}");
        assert!(pieces[0].contains("Smith"));
    }

    #[test]
    fn detects_markdown() {
        assert!(looks_like_markdown("# 标题\n正文"));
        assert!(!looks_like_markdown("普通的一段话，没有结构。"));
        assert!(default_by_sentence(None, "普通文段。"));
        assert!(!default_by_sentence(Some("a.md"), "普通文段。"));
    }
}
