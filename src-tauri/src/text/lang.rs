//! 语言表：界面用中文显示名，接口用语言代码。移植自旧版 `constants.py`。
//!
//! 语言目录在这里集中维护：新增一门语言 = 加进 `CATALOG` + 对应家族的代码表。
//! 前端下拉通过 `languages_list` 命令按当前后端动态拉取，不在前端写死语言表。

pub const AUTO_LANG: &str = "自动检测";

/// 语言目录：(显示名, 通用代码)。LLM 后端、文件名、兜底映射都用这张表。
pub const CATALOG: &[(&str, &str)] = &[
    ("中文", "zh"),
    ("英文", "en"),
    ("日文", "ja"),
    ("韩文", "ko"),
    ("法文", "fr"),
    ("德文", "de"),
    ("俄文", "ru"),
    ("西班牙文", "es"),
    ("葡萄牙文", "pt"),
    ("意大利文", "it"),
    ("阿拉伯文", "ar"),
    ("泰文", "th"),
    ("越南文", "vi"),
    ("印尼文", "id"),
    ("土耳其文", "tr"),
    ("波兰文", "pl"),
    ("荷兰文", "nl"),
    ("希腊文", "el"),
];

/// 腾讯 / 阿里云家族的接口代码（与通用代码一致）。列出 = 该家族支持；
/// 官方语种表不含波兰 / 荷兰 / 希腊，宁可不列也不能让接口报「不支持的语言」。
pub const API_CODES: &[(&str, &str)] = &[
    ("中文", "zh"),
    ("英文", "en"),
    ("日文", "ja"),
    ("韩文", "ko"),
    ("法文", "fr"),
    ("德文", "de"),
    ("俄文", "ru"),
    ("西班牙文", "es"),
    ("葡萄牙文", "pt"),
    ("意大利文", "it"),
    ("阿拉伯文", "ar"),
    ("泰文", "th"),
    ("越南文", "vi"),
    ("印尼文", "id"),
    ("土耳其文", "tr"),
];

/// 百度家族（fanyi-api.baidu.com 的 llm / general 两个端点共用官方语种表：
/// jp / kor / fra / spa / ara / vie…）。通用表不含印尼 / 土耳其。
pub const BAIDU_CODES: &[(&str, &str)] = &[
    ("中文", "zh"),
    ("英文", "en"),
    ("日文", "jp"),
    ("韩文", "kor"),
    ("法文", "fra"),
    ("德文", "de"),
    ("俄文", "ru"),
    ("西班牙文", "spa"),
    ("葡萄牙文", "pt"),
    ("意大利文", "it"),
    ("阿拉伯文", "ara"),
    ("泰文", "th"),
    ("越南文", "vie"),
    ("波兰文", "pl"),
    ("荷兰文", "nl"),
    ("希腊文", "el"),
];

fn lookup(table: &'static [(&'static str, &'static str)], display: &str) -> Option<&'static str> {
    let d = display.trim();
    table
        .iter()
        .find(|(name, _)| *name == d)
        .map(|(_, code)| *code)
}

fn is_known_display(value: &str) -> bool {
    CATALOG.iter().any(|(name, _)| *name == value)
}

/// 显示名 → 通用语言代码（未知 / 自动检测 → auto）
pub fn code_of(display: &str) -> &'static str {
    lookup(CATALOG, display).unwrap_or("auto")
}

/// 语言代码 → 显示名（zh-tw / jp / kor / fra / vie 等别名归一）
pub fn display_of(code: &str) -> String {
    let known = match code.trim().to_ascii_lowercase().as_str() {
        "zh" | "zh-cn" | "zh-tw" => Some("中文"),
        "en" => Some("英文"),
        "ja" | "jp" => Some("日文"),
        "ko" | "kor" => Some("韩文"),
        "fr" | "fra" => Some("法文"),
        "de" => Some("德文"),
        "ru" => Some("俄文"),
        "es" | "spa" => Some("西班牙文"),
        "pt" => Some("葡萄牙文"),
        "it" => Some("意大利文"),
        "ar" | "ara" => Some("阿拉伯文"),
        "th" => Some("泰文"),
        "vi" | "vie" => Some("越南文"),
        "id" => Some("印尼文"),
        "tr" => Some("土耳其文"),
        "pl" => Some("波兰文"),
        "nl" => Some("荷兰文"),
        "el" => Some("希腊文"),
        "auto" => Some(AUTO_LANG),
        _ => None,
    };
    match known {
        Some(name) => name.to_string(),
        None => {
            let d = code.trim();
            // 旧配置里可能直接存的是中文名
            if is_known_display(d) || d == AUTO_LANG {
                d.to_string()
            } else {
                "中文".to_string()
            }
        }
    }
}

/// 输入可能是代码也可能是显示名，统一成显示名
pub fn normalize(value: &str) -> String {
    let v = value.trim();
    if is_known_display(v) || v == AUTO_LANG {
        v.to_string()
    } else {
        display_of(v)
    }
}

/// 腾讯 / 阿里云家族的接口代码（未收录的退回通用代码；
/// 语言列表命令会先按家族过滤，正常不会走到退路）
pub fn api_code(display: &str) -> &'static str {
    lookup(API_CODES, display).unwrap_or_else(|| code_of(display))
}

/// 百度家族的接口代码
pub fn baidu_code(display: &str) -> &'static str {
    lookup(BAIDU_CODES, display).unwrap_or_else(|| code_of(display))
}

/// 全量目录的目标语言显示名（CATALOG 顺序），LLM 平台用
pub fn all_displays() -> Vec<String> {
    CATALOG.iter().map(|(name, _)| name.to_string()).collect()
}

/// 家族代码表 → 显示名列表（保持表内顺序）
pub fn displays_of_table(table: &[(&str, &str)]) -> Vec<String> {
    table.iter().map(|(name, _)| name.to_string()).collect()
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
        assert_eq!(normalize("vie"), "越南文");
        assert_eq!(normalize("中文"), "中文");
        assert_eq!(normalize("auto"), AUTO_LANG);
        assert_eq!(code_of("日文"), "ja");
        assert_eq!(code_of("葡萄牙文"), "pt");
        assert_eq!(api_code("日文"), "ja");
        assert_eq!(api_code("西班牙文"), "es");
        assert_eq!(baidu_code("日文"), "jp");
        assert_eq!(baidu_code("韩文"), "kor");
        assert_eq!(baidu_code("法文"), "fra");
        assert_eq!(display_of("zh-tw"), "中文");
        assert_eq!(for_filename("英文"), "英文");
    }

    #[test]
    fn catalog_covers_family_tables() {
        // 家族表里的每门语言都必须在目录里，语言列表命令才能按显示名过滤
        for (name, _) in API_CODES.iter().chain(BAIDU_CODES.iter()) {
            assert!(is_known_display(name), "{name} 不在 CATALOG 里");
        }
        // LLM 全量目录不小于任何家族
        assert!(all_displays().len() >= API_CODES.len());
        assert!(all_displays().len() >= BAIDU_CODES.len());
    }
}
