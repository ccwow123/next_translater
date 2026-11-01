//! 系统提示词生成与 LLM 输出清理。移植自旧版 `constants.py` 的
//! `build_system_prompt` / `strip_fences`，四个语言方向分支逐字保留。
//!
//! 方向一律由程序按实际 from/to 注入；用户自定义文本只当「附加要求」追加在后面
//! （可用 `{from}` / `{to}` 占位符引用方向）。这样换语言对、批量、反译都不会
//! 被写死的「翻译为中文」这类句子带偏。

use super::lang::AUTO_LANG;

pub use super::llm_json::strip_fences;

/// 内置要求，四条与旧版逐字一致
pub const DEFAULT_REQUIREMENTS: &str = "1. 忠实原文，保持段落结构、换行和标点。\n\
2. 保留原文中的 Markdown 排版标记（如 **加粗**、*斜体*、[链接文字](url)、行内代码 `code`），\
只翻译其中的文字内容，不要改动这些标记。\n\
3. 术语规范，说明性语气，保持科普基调。\n\
4. 只输出译文本身，不要任何解释、开头语或结尾语。";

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

    format!("{role}。要求：\n{DEFAULT_REQUIREMENTS}")
}

/// 把自定义文本里的方向占位符换成实际语言名
pub fn render_placeholders(text: &str, src_name: &str, dst_name: &str) -> String {
    text.replace("{from}", src_name).replace("{to}", dst_name)
}

/// 最终 system 提示词：内置角色 + 内置要求，用户附加要求非空时追加在后面
pub fn system_for(src_name: &str, dst_name: &str, extra: &str) -> String {
    let mut out = build_system_prompt(src_name, dst_name);
    let tail = render_placeholders(extra.trim(), src_name, dst_name);
    if !tail.is_empty() {
        out.push_str("\n\n");
        out.push_str(&tail);
    }
    out
}

/// 旧版把整段提示词存进 `system`（角色句里写死了方向），迁移成「附加要求」：
/// 剥掉角色句和「要求：」标签，只留用户自己写的条目；剩下的就是内置四条时直接清空。
/// 返回 `None` 表示不是旧格式，无需改动（保证 normalize 幂等）。
pub fn migrate_legacy_system(system: &str) -> Option<String> {
    let s = system.trim();
    if !s.starts_with("你是一名") {
        return None;
    }
    let tail = s.split_once("要求：").map(|(_, t)| t.trim()).unwrap_or("");
    if tail.is_empty() || squash(tail) == squash(DEFAULT_REQUIREMENTS) {
        Some(String::new())
    } else {
        Some(tail.to_string())
    }
}

/// 去空白后比较，避免旧配置里换行/缩进差异导致误判
fn squash(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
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
    fn extra_is_appended_after_builtin() {
        let s = system_for("中文", "英文", "  术语按 glossary 表统一。 ");
        assert!(s.starts_with("你是一名专业的中文→英文翻译"));
        assert!(s.ends_with("术语按 glossary 表统一。"));

        // 空附加要求等价于只用内置
        assert_eq!(system_for("中文", "英文", "  "), build_system_prompt("中文", "英文"));
    }

    #[test]
    fn placeholders_follow_direction() {
        let s = system_for("中文", "英文", "本段方向 {from} → {to}");
        assert!(s.ends_with("本段方向 中文 → 英文"));
        // 反译方向交换后同样成立
        let r = system_for("英文", "中文", "本段方向 {from} → {to}");
        assert!(r.ends_with("本段方向 英文 → 中文"));
    }

    #[test]
    fn migrates_legacy_snapshot() {
        // 旧版「恢复默认」写入的整段快照 → 清空
        let snapshot = format!("你是一名专业的自动识别源语言的翻译，请先判断源文本是什么语言，再将其完整翻译为中文。要求：\n{DEFAULT_REQUIREMENTS}");
        assert_eq!(migrate_legacy_system(&snapshot), Some(String::new()));

        // 用户自己加的条目要保留
        let custom = format!("你是一名专业的中文→日文翻译，请完整翻译为日文。要求：\n{DEFAULT_REQUIREMENTS}\n5. 人名保留原文罗马字。");
        assert_eq!(
            migrate_legacy_system(&custom),
            Some(format!("{DEFAULT_REQUIREMENTS}\n5. 人名保留原文罗马字。"))
        );

        // 新格式（附加要求）不动
        assert_eq!(migrate_legacy_system("术语按 glossary 统一。"), None);
        assert_eq!(migrate_legacy_system(""), None);
    }

    #[test]
    fn strips_fence() {
        assert_eq!(strip_fences("```\nabc\n```"), "abc");
        assert_eq!(strip_fences("abc"), "abc");
    }
}
