//! 系统提示词生成与 LLM 输出清理。移植自旧版 `constants.py` 的
//! `build_system_prompt` / `strip_fences`，四个语言方向分支逐字保留。

use super::lang::AUTO_LANG;

pub use super::llm_json::strip_fences;

/// 按源/目标语言构造角色设定；两边都是「自动检测」时让模型先识别语言
pub fn build_system_prompt(src_name: &str, dst_name: &str) -> String {
    let is_auto = |s: &str| s == AUTO_LANG || s == "auto";

    let role = if is_auto(src_name) && is_auto(dst_name) {
        "你是一名专业的自动翻译，请先识别源文本的语言，再将其完整翻译为对应的目标语言".to_string()
    } else if is_auto(src_name) {
        format!("你是一名专业的自动识别源语言的翻译，请先判断源文本是什么语言，再将其完整翻译为{dst_name}")
    } else if is_auto(dst_name) {
        format!("你是一名专业的{src_name}翻译，请将用户提供的文本翻译回其源语言")
    } else {
        format!("你是一名专业的{src_name}→{dst_name}翻译，请将用户提供的文本完整翻译为{dst_name}")
    };

    format!(
        "{role}。要求：\n\
         1. 忠实原文，保持段落结构、换行和标点。\n\
         2. 保留原文中的 Markdown 排版标记（如 **加粗**、*斜体*、[链接文字](url)、行内代码 `code`），\
         只翻译其中的文字内容，不要改动这些标记。\n\
         3. 术语规范，说明性语气，保持科普基调。\n\
         4. 只输出译文本身，不要任何解释、开头语或结尾语。"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_branches() {
        let a = build_system_prompt("自动检测", "中文");
        assert!(a.contains("自动识别源语言"));
        assert!(a.ends_with("只输出译文本身，不要任何解释、开头语或结尾语。"));

        let b = build_system_prompt("自动检测", "自动检测");
        assert!(b.contains("先识别源文本的语言"));

        let c = build_system_prompt("中文", "自动检测");
        assert!(c.contains("翻译回其源语言"));

        let d = build_system_prompt("中文", "英文");
        assert!(d.starts_with("你是一名专业的中文→英文翻译"));
    }

    #[test]
    fn strips_fence() {
        assert_eq!(strip_fences("```\nabc\n```"), "abc");
        assert_eq!(strip_fences("abc"), "abc");
    }
}
