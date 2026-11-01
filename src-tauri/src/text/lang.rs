//! 语言表：界面用中文显示名，接口用语言代码。移植自旧版 `constants.py`。

pub const AUTO_LANG: &str = "自动检测";

/// 目标语言可选值（源语言额外多一个「自动检测」）
pub const TARGETS: [&str; 7] = ["中文", "英文", "日文", "韩文", "法文", "德文", "俄文"];

/// 显示名 → 语言代码
pub fn code_of(display: &str) -> &'static str {
    match display.trim() {
        "中文" => "zh",
        "英文" => "en",
        "日文" => "ja",
        "韩文" => "ko",
        "法文" => "fr",
        "德文" => "de",
        "俄文" => "ru",
        AUTO_LANG => "auto",
        _ => "auto",
    }
}

/// 语言代码 → 显示名（ja / jp 都归到日文）
pub fn display_of(code: &str) -> String {
    match code.trim().to_ascii_lowercase().as_str() {
        "zh" | "zh-cn" | "zh-tw" => "中文",
        "en" => "英文",
        "ja" | "jp" => "日文",
        "ko" => "韩文",
        "fr" => "法文",
        "de" => "德文",
        "ru" => "俄文",
        "auto" => AUTO_LANG,
        other => {
            // 旧配置里可能直接存的是中文名
            if TARGETS.contains(&other) || other == AUTO_LANG {
                return other.to_string();
            }
            "中文"
        }
    }
    .to_string()
}

/// 输入可能是代码也可能是显示名，统一成显示名
pub fn normalize(value: &str) -> String {
    if TARGETS.contains(&value.trim()) || value.trim() == AUTO_LANG {
        value.trim().to_string()
    } else {
        display_of(value)
    }
}

/// 通用的接口语言代码（腾讯 / 阿里 / 彩云都用 ja）
pub fn api_code(display: &str) -> &'static str {
    code_of(display)
}

/// 百度用 jp 表示日文（其余与通用代码一致）
pub fn baidu_code(display: &str) -> &'static str {
    match code_of(display) {
        "ja" => "jp",
        other => other,
    }
}

/// 导出文件名里用的语言名（旧版命名规则：<原名>-<语言>翻译<扩展名>）
pub fn for_filename(display: &str) -> String {
    let d = normalize(display);
    if d == AUTO_LANG {
        "自动".into()
    } else {
        d
    }
}

/// 用字符集统计粗略判断一段文本的语言，返回显示名。
///
/// 只服务于「剪贴板内容已经是目标语言就跳过翻译」这一个用途，不追求准确率：
/// - 假名 / 谚文是专有文字，出现即判定（日文里必然有假名，中文里不会有）
/// - 汉字 / 西里尔 / 拉丁三者取占优者，且必须**严格过半**，避免「中文里夹英文」被误判
/// - 法文与德文无法与英文可靠区分，一律按英文参与比较
/// - 纯汉字且没有假名的日文会被判成中文（已知局限）
/// - 纯数字、纯符号、样本不足返回 `None`，调用方不跳过
pub fn detect_display(text: &str) -> Option<&'static str> {
    let mut zh = 0usize;
    let mut kana = 0usize;
    let mut ko = 0usize;
    let mut ru = 0usize;
    let mut latin = 0usize;

    for c in text.chars().filter(|c| !c.is_whitespace()).take(200) {
        let u = c as u32;
        if (0x3040..=0x30FF).contains(&u) || (0x31F0..=0x31FF).contains(&u) {
            kana += 1;
        } else if (0xAC00..=0xD7AF).contains(&u)
            || (0x1100..=0x11FF).contains(&u)
            || (0x3130..=0x318F).contains(&u)
        {
            ko += 1;
        } else if (0x4E00..=0x9FFF).contains(&u)
            || (0x3400..=0x4DBF).contains(&u)
            || (0xF900..=0xFAFF).contains(&u)
        {
            zh += 1;
        } else if (0x0400..=0x04FF).contains(&u) {
            ru += 1;
        } else if c.is_alphabetic() {
            latin += 1;
        }
    }

    if kana > 0 {
        return Some("日文");
    }
    if ko > 0 && ko >= zh {
        return Some("韩文");
    }

    let total = zh + ru + latin;
    if total == 0 {
        return None;
    }
    let (n, name) = if zh >= ru && zh >= latin {
        (zh, "中文")
    } else if ru >= latin {
        (ru, "俄文")
    } else {
        (latin, "英文")
    };
    if n * 2 > total {
        Some(name)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_by_script() {
        assert_eq!(detect_display("这是一段中文原文"), Some("中文"));
        assert_eq!(detect_display("これは日本語のテキストです"), Some("日文"));
        assert_eq!(detect_display("안녕하세요 반갑습니다"), Some("韩文"));
        assert_eq!(detect_display("Это русский текст"), Some("俄文"));
        assert_eq!(detect_display("Hello world, this is a test."), Some("英文"));
    }

    #[test]
    fn refuses_to_guess_on_poor_evidence() {
        assert_eq!(detect_display(""), None);
        assert_eq!(detect_display("12345 !!! ---"), None);
        // 中英正好各占一半：不猜，交给后端翻译
        assert_eq!(detect_display("Abcd发布模型"), None);
    }

    #[test]
    fn maps_codes_and_names() {
        assert_eq!(normalize("zh"), "中文");
        assert_eq!(normalize("jp"), "日文");
        assert_eq!(normalize("中文"), "中文");
        assert_eq!(normalize("auto"), AUTO_LANG);
        assert_eq!(code_of("日文"), "ja");
        assert_eq!(api_code("日文"), "ja");
        assert_eq!(baidu_code("日文"), "jp");
        assert_eq!(for_filename("英文"), "英文");
    }
}
