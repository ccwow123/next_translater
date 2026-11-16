use crate::store::schema::{
    AppConfig, SelectionConfig, AUTO_HIDE_DELAY_MAX, AUTO_HIDE_DELAY_MIN, AUTO_HIDE_STRIP_MAX,
    AUTO_HIDE_STRIP_MIN,
};
use crate::store::config as config_store;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;

/// 后台轮询循环每 tick 读的小拷贝：只含开关与数值，不含任何密钥。
/// 每 150ms 克隆整份 `AppConfig`（里面是 DPAPI 解出来的明文密钥）没有必要。
#[derive(Clone, Copy, Debug, Default)]
pub struct Behavior {
    pub always_on_top: bool,
    pub auto_hide: bool,
    pub auto_hide_delay_ms: u32,
    pub auto_hide_strip_px: u32,
    pub clipboard_watch: bool,
    pub clipboard_auto_translate: bool,
    pub clipboard_popup: bool,
    pub clipboard_max_chars: u32,
    pub selection_enabled: bool,
    pub selection_auto_on_select: bool,
    pub selection_auto_delay_ms: u32,
    /// 允许浮层「替换」把译文写回源程序
    pub selection_replace: bool,
}

impl Behavior {
    pub fn from_config(cfg: &AppConfig) -> Self {
        Self {
            always_on_top: cfg.window.always_on_top,
            auto_hide: cfg.window.auto_hide,
            auto_hide_delay_ms: cfg.window.auto_hide_delay_ms,
            auto_hide_strip_px: cfg.window.auto_hide_strip_px,
            clipboard_watch: cfg.clipboard.watch,
            clipboard_auto_translate: cfg.clipboard.auto_translate,
            clipboard_popup: cfg.clipboard.popup,
            clipboard_max_chars: cfg.clipboard.max_chars,
            selection_enabled: cfg.selection.enabled,
            selection_auto_on_select: cfg.selection.auto_on_select,
            selection_auto_delay_ms: cfg.selection.auto_delay_ms,
            selection_replace: cfg.selection.replace_enabled,
        }
    }
}

pub struct AppState {
    config: RwLock<AppConfig>,
    /// 与 `config.window` 的四个行为字段保持一致，供轮询循环廉价读取
    behavior: RwLock<Behavior>,
    /// 状态栏的「临时暂停」：只作用于本次会话，不落盘
    clipboard_paused: AtomicBool,
    /// 加载时解密失败的字段，首次启动后由 UI 提示用户重填
    pub decrypt_failures: Vec<String>,
}

impl AppState {
    pub fn new() -> Self {
        let (cfg, failures) = config_store::load();
        let behavior = Behavior::from_config(&cfg);
        Self {
            config: RwLock::new(cfg),
            behavior: RwLock::new(behavior),
            clipboard_paused: AtomicBool::new(false),
            decrypt_failures: failures,
        }
    }

    pub fn config(&self) -> AppConfig {
        self.config
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// 轮询循环用；锁中毒时回默认值（全关），不 panic
    pub fn behavior(&self) -> Behavior {
        self.behavior.read().map(|g| *g).unwrap_or_default()
    }

    pub fn replace_config(&self, cfg: AppConfig) {
        if let Ok(mut g) = self.behavior.write() {
            *g = Behavior::from_config(&cfg);
        }
        if let Ok(mut g) = self.config.write() {
            *g = cfg;
        }
    }

    /// 图钉 / 设置页开关的即时生效路径：先写行为位，再回写内存里的 `config.window`，
    /// 保证「行为」与「配置」两份状态不背离（落盘仍由前端防抖 patch 负责）。
    /// 只收四个行为字段，避免为此克隆整份含密钥的 `AppConfig`。
    pub fn apply_window_behavior(
        &self,
        always_on_top: bool,
        auto_hide: bool,
        auto_hide_delay_ms: u32,
        auto_hide_strip_px: u32,
    ) {
        // 与 `schema.rs` 的 `normalize()` 用同一套区间，避免行为位和磁盘契约两套口径
        let auto_hide_delay_ms =
            auto_hide_delay_ms.clamp(AUTO_HIDE_DELAY_MIN, AUTO_HIDE_DELAY_MAX);
        let auto_hide_strip_px =
            auto_hide_strip_px.clamp(AUTO_HIDE_STRIP_MIN, AUTO_HIDE_STRIP_MAX);
        if let Ok(mut g) = self.behavior.write() {
            g.always_on_top = always_on_top;
            g.auto_hide = auto_hide;
            g.auto_hide_delay_ms = auto_hide_delay_ms;
            g.auto_hide_strip_px = auto_hide_strip_px;
        }
        if let Ok(mut g) = self.config.write() {
            g.window.always_on_top = always_on_top;
            g.window.auto_hide = auto_hide;
            g.window.auto_hide_delay_ms = auto_hide_delay_ms;
            g.window.auto_hide_strip_px = auto_hide_strip_px;
        }
    }

    /// 划词设置即时生效：写行为位 + 回写 `config.selection`，落盘仍由前端防抖 patch 负责。
    /// 热键/钩子是否真正重注册由 `selection::reload` 读取配置后决定。
    pub fn apply_selection_behavior(&self, selection: SelectionConfig) {
        let behavior = if let Ok(mut g) = self.config.write() {
            g.selection = selection;
            Behavior::from_config(&g)
        } else {
            return;
        };
        if let Ok(mut g) = self.behavior.write() {
            *g = behavior;
        }
    }

    pub fn clipboard_paused(&self) -> bool {
        self.clipboard_paused.load(Ordering::Relaxed)
    }

    pub fn set_clipboard_paused(&self, paused: bool) {
        self.clipboard_paused.store(paused, Ordering::Relaxed);
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
