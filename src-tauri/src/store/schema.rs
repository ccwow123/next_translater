//! 磁盘契约。字段名与前端 `src/lib/types.ts` 一一对应，改动必须两边同步。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 4：`system` 从「整段系统提示词」改成「附加要求」（方向由程序按语言对注入）
pub const CONFIG_VERSION: u32 = 4;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
    System,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::Dark
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    Blue,
    Violet,
    Teal,
    Amber,
    Rose,
}

impl Default for Accent {
    fn default() -> Self {
        Accent::Blue
    }
}

/// 内置 LLM 后端已并入「OpenAI 平台」，全新安装没有可用平台时先落在百度上
fn default_backend() -> String {
    "baidu".into()
}
fn default_from() -> String {
    "自动检测".into()
}
fn default_to() -> String {
    "中文".into()
}
fn default_max_tokens() -> u32 {
    4096
}
/// 界面字号百分比：100 = 设计基准，可调区间 85 ~ 130
fn default_font_scale() -> u32 {
    100
}
pub const FONT_SCALE_MIN: u32 = 85;
pub const FONT_SCALE_MAX: u32 = 130;
fn default_retry() -> u32 {
    2
}
fn default_parallel() -> u32 {
    3
}
fn default_region() -> String {
    "ap-guangzhou".into()
}
fn default_sf_base() -> String {
    "https://api.siliconflow.cn/v1".into()
}
fn default_lm_base() -> String {
    "http://localhost:1234/v1".into()
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct BaiduConfig {
    pub appid: String,
    pub secret: String,
    /// "llm" 走大模型端点，"general" 走通用翻译端点
    pub mode: String,
}

impl BaiduConfig {
    fn normalize(&mut self) {
        if self.mode.is_empty() {
            self.mode = "llm".into();
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SiliconflowConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
}

impl Default for SiliconflowConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: default_sf_base(),
            model: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct LmStudioConfig {
    pub base_url: String,
    pub model: String,
}

impl Default for LmStudioConfig {
    fn default() -> Self {
        Self {
            base_url: default_lm_base(),
            model: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct TencentConfig {
    pub secret_id: String,
    pub secret_key: String,
    pub region: String,
}

impl Default for TencentConfig {
    fn default() -> Self {
        Self {
            secret_id: String::new(),
            secret_key: String::new(),
            region: default_region(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AliyunConfig {
    pub access_key_id: String,
    pub access_key_secret: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct CaiyunConfig {
    pub token: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Providers {
    pub baidu: BaiduConfig,
    pub siliconflow: SiliconflowConfig,
    pub lmstudio: LmStudioConfig,
    pub tencent: TencentConfig,
    pub alicloud: AliyunConfig,
    pub caiyun: CaiyunConfig,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct CustomPlatform {
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

/// 贴边收起：鼠标离开窗口多久后收起（毫秒）与条带可见宽度（像素）的可调区间。
/// 前端 `src/pages/settings/Behavior.tsx` 的滑块区间必须与这里一致。
pub const AUTO_HIDE_DELAY_MIN: u32 = 200;
pub const AUTO_HIDE_DELAY_MAX: u32 = 3000;
pub const AUTO_HIDE_STRIP_MIN: u32 = 4;
pub const AUTO_HIDE_STRIP_MAX: u32 = 24;

fn default_auto_hide_delay() -> u32 {
    700
}
fn default_auto_hide_strip() -> u32 {
    8
}
/// 小于这个值的宽或高一定不是真实窗口尺寸（收起条带只有 4~24px），按「未记录」处理
const WINDOW_MIN_RECORD: u32 = 200;

/// 几何字段的语义（写错会每次收起漂移）：
/// - `w` / `h`：窗口**内尺寸**（client area，物理像素），对应 `set_size`
/// - `x` / `y`：窗口**外位置**（含边框，物理像素），对应 `set_position`
/// - `w == 0 || h == 0`、`x/y == None` 表示「从未记录」，启动时沿用 tauri.conf 的中置尺寸
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct WindowState {
    pub w: u32,
    pub h: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
    /// 窗口置顶；侧边栏图钉与设置页开关共用
    pub always_on_top: bool,
    /// 贴边自动收起
    pub auto_hide: bool,
    /// 鼠标离开窗口多久后收起
    pub auto_hide_delay_ms: u32,
    /// 收起后留在屏幕边缘的可见宽度 / 高度
    pub auto_hide_strip_px: u32,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            w: 0,
            h: 0,
            x: None,
            y: None,
            always_on_top: false,
            auto_hide: false,
            auto_hide_delay_ms: default_auto_hide_delay(),
            auto_hide_strip_px: default_auto_hide_strip(),
        }
    }
}

fn default_clipboard_max_chars() -> u32 {
    8000
}
pub const CLIPBOARD_MAX_CHARS_MIN: u32 = 200;
pub const CLIPBOARD_MAX_CHARS_MAX: u32 = 50000;

/// 剪贴板监控设置。注意：`watch == false` 时不要用 `normalize()` 清空另外两项，
/// 否则用户关一次监控就把偏好抹掉了；门控一律放在运行时（`clipboard.rs` 的轮询循环里）。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct ClipboardConfig {
    /// 监控剪贴板
    pub watch: bool,
    /// 读到新内容直接用当前后端翻译
    pub auto_translate: bool,
    /// 翻译成功后用划词浮层弹一次（浮层不抢焦点，点外部收起）
    pub popup: bool,
    /// 超过这个字符数直接忽略
    pub max_chars: u32,
}

impl Default for ClipboardConfig {
    fn default() -> Self {
        Self {
            watch: false,
            auto_translate: false,
            popup: true,
            max_chars: default_clipboard_max_chars(),
        }
    }
}

fn default_selection_hotkey() -> String {
    "Alt+Q".into()
}
fn default_selection_auto_delay() -> u32 {
    150
}
/// 划词松手后等待多久再取词：太短会抢在目标程序更新选区之前，太长会显得迟钝
pub const SELECTION_AUTO_DELAY_MIN: u32 = 50;
pub const SELECTION_AUTO_DELAY_MAX: u32 = 2000;
pub const SELECTION_MAX_CHARS_MIN: u32 = 200;
pub const SELECTION_MAX_CHARS_MAX: u32 = 50000;

/// 桌面划词翻译设置。`enabled == false` 时完全不注册热键与鼠标钩子。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SelectionConfig {
    /// 总开关
    pub enabled: bool,
    /// 全局快捷键，如 "Alt+Q"；解析失败时注册会失败并保留原值
    pub hotkey: String,
    /// 选中后自动触发（否则只走热键）
    pub auto_on_select: bool,
    /// 松手后等待多久再取词（毫秒）
    pub auto_delay_ms: u32,
    /// 取词后把用户原剪贴板文本写回
    pub restore_clipboard: bool,
    /// 允许浮层「替换」把译文写回源程序的选区（总开关，关掉后按钮置灰）
    pub replace_enabled: bool,
    /// 超过这个字符数直接忽略
    pub max_chars: u32,
}

impl Default for SelectionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            hotkey: default_selection_hotkey(),
            auto_on_select: false,
            auto_delay_ms: default_selection_auto_delay(),
            restore_clipboard: true,
            replace_enabled: true,
            max_chars: default_clipboard_max_chars(),
        }
    }
}

impl SelectionConfig {
    fn normalize(&mut self) {
        let hotkey = self.hotkey.trim();
        if hotkey.is_empty() {
            self.hotkey = default_selection_hotkey();
        } else {
            self.hotkey = hotkey.to_string();
        }
        self.auto_delay_ms = self
            .auto_delay_ms
            .clamp(SELECTION_AUTO_DELAY_MIN, SELECTION_AUTO_DELAY_MAX);
        if self.max_chars == 0 {
            self.max_chars = default_clipboard_max_chars();
        }
        self.max_chars = self
            .max_chars
            .clamp(SELECTION_MAX_CHARS_MIN, SELECTION_MAX_CHARS_MAX);
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AppConfig {
    pub version: u32,
    pub backend: String,
    pub from: String,
    pub to: String,
    pub theme: Theme,
    pub accent: Accent,
    /// 界面字号百分比（85 ~ 130），前端换算成 --font-scale
    pub font_scale: u32,
    pub max_tokens: u32,
    pub retry: u32,
    pub parallel: u32,
    /// 附加提示词：只描述风格与约束，语言方向由程序按 from/to 注入
    pub system: String,
    pub window: WindowState,
    pub clipboard: ClipboardConfig,
    pub selection: SelectionConfig,
    pub providers: Providers,
    pub custom_platforms: Vec<CustomPlatform>,
    /// 键：custom:<平台名>（旧版本还有 siliconflow / lmstudio，迁移时改写）
    pub models: BTreeMap<String, Vec<String>>,
    /// 旧配置是否已导入过，导入后永不再弹窗
    pub legacy_imported: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            backend: default_backend(),
            from: default_from(),
            to: default_to(),
            theme: Theme::default(),
            accent: Accent::default(),
            font_scale: default_font_scale(),
            max_tokens: default_max_tokens(),
            retry: default_retry(),
            parallel: default_parallel(),
            system: String::new(),
            window: WindowState::default(),
            clipboard: ClipboardConfig::default(),
            selection: SelectionConfig::default(),
            providers: Providers::default(),
            custom_platforms: Vec::new(),
            models: BTreeMap::new(),
            legacy_imported: false,
        }
    }
}

impl AppConfig {
    /// 内置的 OpenAI 兼容后端（硅基流动 / LM Studio）已并入「OpenAI 平台」：
    /// 把旧配置物化成平台记录，顺便把模型列表与当前后端指过去。幂等，字段清空后不再触发。
    fn hoist_openai_backends(&mut self) {
        const SF: &str = "硅基流动";
        let sf = self.providers.siliconflow.clone();
        if !sf.api_key.is_empty() || !sf.model.is_empty() {
            if !self.custom_platforms.iter().any(|p| p.name == SF) {
                self.custom_platforms.push(CustomPlatform {
                    name: SF.into(),
                    base_url: sf.base_url.clone(),
                    api_key: sf.api_key.clone(),
                    model: sf.model.clone(),
                });
            }
            if let Some(list) = self.models.remove("siliconflow") {
                self.models.entry(format!("custom:{SF}")).or_insert(list);
            }
            self.providers.siliconflow = SiliconflowConfig::default();
            if self.backend == "siliconflow" {
                self.backend = format!("custom:{SF}");
            }
        }

        const LM: &str = "LM Studio 本地";
        let lm = self.providers.lmstudio.clone();
        if !lm.model.is_empty() {
            if !self.custom_platforms.iter().any(|p| p.name == LM) {
                self.custom_platforms.push(CustomPlatform {
                    name: LM.into(),
                    base_url: lm.base_url.clone(),
                    // 旧代码对 LM Studio 固定发这个 key，搬家后保持一致
                    api_key: "lm-studio".into(),
                    model: lm.model.clone(),
                });
            }
            if let Some(list) = self.models.remove("lmstudio") {
                self.models.entry(format!("custom:{LM}")).or_insert(list);
            }
            self.providers.lmstudio = LmStudioConfig::default();
            if self.backend == "lmstudio" {
                self.backend = format!("custom:{LM}");
            }
        }
    }

    /// 当前 backend 是否仍指向一个真实存在的后端
    fn backend_exists(&self) -> bool {
        match self.backend.as_str() {
            "baidu" | "tencent" | "alicloud" | "caiyun" => true,
            other => other.strip_prefix("custom:").map_or(false, |name| {
                self.custom_platforms.iter().any(|p| p.name == name)
            }),
        }
    }

    /// 窗口行为参数钳制。几何字段只要宽或高小于 `WINDOW_MIN_RECORD` 就整体视为
    /// 「未记录」并清空位置——收起态的窄条绝不该被当成用户的窗口尺寸存下来。
    fn normalize_window(&mut self) {
        let w = &mut self.window;
        w.auto_hide_delay_ms = w
            .auto_hide_delay_ms
            .clamp(AUTO_HIDE_DELAY_MIN, AUTO_HIDE_DELAY_MAX);
        if w.auto_hide_strip_px == 0 {
            w.auto_hide_strip_px = default_auto_hide_strip();
        }
        w.auto_hide_strip_px = w
            .auto_hide_strip_px
            .clamp(AUTO_HIDE_STRIP_MIN, AUTO_HIDE_STRIP_MAX);
        if w.w < WINDOW_MIN_RECORD || w.h < WINDOW_MIN_RECORD {
            w.w = 0;
            w.h = 0;
            w.x = None;
            w.y = None;
        }
    }

    /// 剪贴板设置钳制。这里**不**因为 `watch == false` 去清空 `auto_translate`：
    /// 用户临时关掉监控不该丢掉「自动翻译」的偏好，门控放在运行时。
    fn normalize_clipboard(&mut self) {
        if self.clipboard.max_chars == 0 {
            self.clipboard.max_chars = default_clipboard_max_chars();
        }
        self.clipboard.max_chars = self
            .clipboard
            .max_chars
            .clamp(CLIPBOARD_MAX_CHARS_MIN, CLIPBOARD_MAX_CHARS_MAX);
    }

    /// 划词设置钳制。同样不因 `enabled == false` 清空其他偏好——门控在运行时。
    fn normalize_selection(&mut self) {
        self.selection.normalize();
    }

    /// 读取后做一次轻量归一，避免前端拿到半成品结构
    pub fn normalize(&mut self) {
        let loaded_version = self.version;
        self.version = CONFIG_VERSION;
        // v4 之前 system 存的是整段提示词（方向写死），迁移成「附加要求」；只在跨版本时做一次
        if loaded_version < 4 {
            if let Some(next) = crate::text::prompt::migrate_legacy_system(&self.system) {
                self.system = next;
            }
        }
        // 0 视为字段缺失（旧配置文件），回落默认值；其余值钳进可调区间
        if self.font_scale == 0 {
            self.font_scale = default_font_scale();
        }
        self.font_scale = self.font_scale.clamp(FONT_SCALE_MIN, FONT_SCALE_MAX);
        self.normalize_window();
        self.normalize_clipboard();
        self.normalize_selection();
        if self.max_tokens == 0 {
            self.max_tokens = default_max_tokens();
        }
        if self.parallel == 0 {
            self.parallel = default_parallel();
        }
        if self.providers.siliconflow.base_url.is_empty() {
            self.providers.siliconflow.base_url = default_sf_base();
        }
        if self.providers.lmstudio.base_url.is_empty() {
            self.providers.lmstudio.base_url = default_lm_base();
        }
        if self.providers.tencent.region.is_empty() {
            self.providers.tencent.region = default_region();
        }
        self.providers.baidu.normalize();
        self.hoist_openai_backends();
        // 指向已被移除的内置后端（或已删除的平台）时，回退到第一个可用后端
        if !self.backend_exists() {
            self.backend = self
                .custom_platforms
                .first()
                .map(|p| format!("custom:{}", p.name))
                .unwrap_or_else(|| "baidu".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hoists_siliconflow_into_platforms() {
        let mut cfg = AppConfig::default();
        cfg.backend = "siliconflow".into();
        cfg.providers.siliconflow.api_key = "sk-1".into();
        cfg.providers.siliconflow.model = "Qwen/Qwen2.5-7B".into();
        cfg.models.insert("siliconflow".into(), vec!["m1".into()]);

        cfg.normalize();

        assert_eq!(cfg.backend, "custom:硅基流动");
        let p = cfg
            .custom_platforms
            .iter()
            .find(|p| p.name == "硅基流动")
            .expect("应物化成平台");
        assert_eq!(p.api_key, "sk-1");
        assert_eq!(p.model, "Qwen/Qwen2.5-7B");
        assert_eq!(p.base_url, "https://api.siliconflow.cn/v1");
        assert!(cfg.providers.siliconflow.api_key.is_empty());
        assert_eq!(cfg.models.get("custom:硅基流动").unwrap()[0], "m1");

        // 幂等：再跑一次不会多出平台
        cfg.normalize();
        assert_eq!(cfg.custom_platforms.len(), 1);
    }

    #[test]
    fn hoists_lmstudio_with_fixed_key() {
        let mut cfg = AppConfig::default();
        cfg.backend = "lmstudio".into();
        cfg.providers.lmstudio.base_url = "http://127.0.0.1:1234/v1".into();
        cfg.providers.lmstudio.model = "qwen2.5-7b".into();

        cfg.normalize();

        assert_eq!(cfg.backend, "custom:LM Studio 本地");
        let p = cfg
            .custom_platforms
            .iter()
            .find(|p| p.name == "LM Studio 本地")
            .expect("应物化成平台");
        assert_eq!(p.api_key, "lm-studio");
        assert_eq!(p.base_url, "http://127.0.0.1:1234/v1");
    }

    #[test]
    fn falls_back_to_first_available_backend() {
        let mut cfg = AppConfig::default();
        cfg.backend = "siliconflow".into();
        cfg.normalize();
        assert_eq!(cfg.backend, "baidu");

        let mut cfg = AppConfig::default();
        cfg.backend = "custom:已删除".into();
        cfg.custom_platforms.push(CustomPlatform {
            name: "我的".into(),
            base_url: "https://api.example.com/v1".into(),
            api_key: String::new(),
            model: "gpt-4o-mini".into(),
        });
        cfg.normalize();
        assert_eq!(cfg.backend, "custom:我的");
    }

    #[test]
    fn migrates_legacy_system_prompt_once() {
        // v3 的旧配置：system 是整段快照（角色句写死「翻译为中文」）
        let mut cfg = AppConfig::default();
        cfg.version = 3;
        cfg.system = "你是一名专业的自动识别源语言的翻译，请先判断源文本是什么语言，再将其完整翻译为中文。要求：\n1. 忠实原文。".into();
        cfg.normalize();
        assert_eq!(cfg.system, "1. 忠实原文。");
        assert_eq!(cfg.version, CONFIG_VERSION);

        // 已经是 v4 的配置不再动（用户可能故意写「你是一名……」）
        let mut cfg2 = AppConfig::default();
        cfg2.system = "你是一名专业的术语审校，按 glossary 统一译名。".into();
        cfg2.normalize();
        assert_eq!(cfg2.system, "你是一名专业的术语审校，按 glossary 统一译名。");
    }

    #[test]
    fn fills_missing_window_and_clipboard_fields() {
        // 旧配置没有窗口行为字段与 clipboard 段，必须靠 serde(default) 补齐
        let raw = r#"{"version":4,"backend":"baidu","window":{"w":1280,"h":840,"x":100,"y":80}}"#;
        let mut cfg: AppConfig = serde_json::from_str(raw).expect("旧配置应能反序列化");
        assert!(!cfg.window.always_on_top);
        assert!(!cfg.window.auto_hide);
        assert_eq!(cfg.window.auto_hide_delay_ms, default_auto_hide_delay());
        assert_eq!(cfg.window.auto_hide_strip_px, default_auto_hide_strip());
        assert!(!cfg.clipboard.watch);
        assert!(!cfg.clipboard.auto_translate);
        assert_eq!(cfg.clipboard.max_chars, default_clipboard_max_chars());

        cfg.normalize();
        assert_eq!(cfg.window.w, 1280);
        assert_eq!(cfg.window.x, Some(100));
    }

    #[test]
    fn clamps_window_and_clipboard_ranges() {
        let mut cfg = AppConfig::default();
        cfg.window.auto_hide_delay_ms = 10;
        cfg.window.auto_hide_strip_px = 999;
        cfg.clipboard.max_chars = 1;
        cfg.normalize();
        assert_eq!(cfg.window.auto_hide_delay_ms, AUTO_HIDE_DELAY_MIN);
        assert_eq!(cfg.window.auto_hide_strip_px, AUTO_HIDE_STRIP_MAX);
        assert_eq!(cfg.clipboard.max_chars, CLIPBOARD_MAX_CHARS_MIN);

        cfg.window.auto_hide_delay_ms = u32::MAX;
        cfg.clipboard.max_chars = u32::MAX;
        cfg.normalize();
        assert_eq!(cfg.window.auto_hide_delay_ms, AUTO_HIDE_DELAY_MAX);
        assert_eq!(cfg.clipboard.max_chars, CLIPBOARD_MAX_CHARS_MAX);
    }

    #[test]
    fn drops_collapsed_strip_geometry() {
        // 收起态只有 8px 宽，绝不能当成用户窗口尺寸落盘
        let mut cfg = AppConfig::default();
        cfg.window.w = 8;
        cfg.window.h = 840;
        cfg.window.x = Some(1912);
        cfg.window.y = Some(0);
        cfg.normalize();
        assert_eq!(cfg.window.w, 0);
        assert_eq!(cfg.window.h, 0);
        assert_eq!(cfg.window.x, None);
        assert_eq!(cfg.window.y, None);
    }

    #[test]
    fn fills_and_clamps_selection_fields() {
        // 旧配置没有 selection 段：serde(default) 补齐为关闭 + 默认热键
        let raw = r#"{"version":4,"backend":"baidu"}"#;
        let mut cfg: AppConfig = serde_json::from_str(raw).expect("旧配置应能反序列化");
        assert!(!cfg.selection.enabled);
        assert!(!cfg.selection.auto_on_select);
        assert!(cfg.selection.restore_clipboard);
        // 旧配置没有 replace_enabled：默认开启，不能因为升版就悄悄关掉「替换」
        assert!(cfg.selection.replace_enabled);
        assert_eq!(cfg.selection.hotkey, "Alt+Q");

        cfg.selection.hotkey = "   ".into();
        cfg.selection.auto_delay_ms = 1;
        cfg.selection.max_chars = 1;
        cfg.normalize();
        assert_eq!(cfg.selection.hotkey, "Alt+Q");
        assert_eq!(cfg.selection.auto_delay_ms, SELECTION_AUTO_DELAY_MIN);
        assert_eq!(cfg.selection.max_chars, SELECTION_MAX_CHARS_MIN);

        cfg.selection.auto_delay_ms = u32::MAX;
        cfg.selection.max_chars = u32::MAX;
        cfg.normalize();
        assert_eq!(cfg.selection.auto_delay_ms, SELECTION_AUTO_DELAY_MAX);
        assert_eq!(cfg.selection.max_chars, SELECTION_MAX_CHARS_MAX);
    }
}
