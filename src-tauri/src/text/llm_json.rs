//! LLM 输出容错解析：剥 ``` 围栏、去尾逗号、截取首个对象/数组。移植自旧版 `core/llm_json.py`。

use serde_json::Value;

/// 去掉整段被 ``` 包住的外壳
pub fn strip_fences(text: &str) -> String {
    let t = text.trim();
    if !t.starts_with("```") {
        return t.to_string();
    }
    let mut lines: Vec<&str> = t.lines().collect();
    if lines.first().map(|l| l.starts_with("```")).unwrap_or(false) {
        lines.remove(0);
    }
    if lines.last().map(|l| l.trim() == "```").unwrap_or(false) {
        lines.pop();
    }
    lines.join("\n").trim().to_string()
}

/// 去掉 } 或 ] 前的多余逗号
fn drop_trailing_commas(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// 从任意文本里抓出第一个平衡的 {...} 或 [...]
fn first_balanced(s: &str) -> Option<String> {
    let bytes: Vec<char> = s.chars().collect();
    for (start, ch) in bytes.iter().enumerate() {
        let (open, close) = match ch {
            '{' => ('{', '}'),
            '[' => ('[', ']'),
            _ => continue,
        };
        let mut depth = 0i32;
        let mut in_str = false;
        let mut escaped = false;
        for (end, c) in bytes.iter().enumerate().skip(start) {
            if in_str {
                if escaped {
                    escaped = false;
                } else if *c == '\\' {
                    escaped = true;
                } else if *c == '"' {
                    in_str = false;
                }
                continue;
            }
            match *c {
                '"' => in_str = true,
                c if c == open => depth += 1,
                c if c == close => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(bytes[start..=end].iter().collect());
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// 宽松解析：依次尝试直接解析 / 去尾逗号 / 截取平衡片段
pub fn parse_lenient(text: &str) -> Option<Value> {
    let cleaned = strip_fences(text);

    if let Ok(v) = serde_json::from_str::<Value>(&cleaned) {
        return Some(v);
    }
    let no_commas = drop_trailing_commas(&cleaned);
    if let Ok(v) = serde_json::from_str::<Value>(&no_commas) {
        return Some(v);
    }
    if let Some(frag) = first_balanced(&no_commas) {
        if let Ok(v) = serde_json::from_str::<Value>(&frag) {
            return Some(v);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_code_fence() {
        let raw = "```json\n{\"a\": 1}\n```";
        assert_eq!(strip_fences(raw), "{\"a\": 1}");
    }

    #[test]
    fn parses_with_trailing_comma() {
        let v = parse_lenient("结果如下：\n{\"a\": 1, \"b\": [1,2,],}").unwrap();
        assert_eq!(v["a"], 1);
        assert_eq!(v["b"][1], 2);
    }

    #[test]
    fn picks_first_balanced_object() {
        let v = parse_lenient("前言 {\"k\": \"v}\"} 后记").unwrap();
        assert_eq!(v["k"], "v}");
    }

    #[test]
    fn returns_none_for_garbage() {
        assert!(parse_lenient("完全没有 JSON").is_none());
    }
}
