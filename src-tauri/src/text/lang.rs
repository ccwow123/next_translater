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

#[cfg(test)]
mod tests {
    use super::*;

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
