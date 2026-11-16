//! 桌面划词翻译。
//!
//! 结构：
//! - `hook`：一条常驻消息循环线程，负责全局热键与低级鼠标钩子；回调只做轻量判定后
//!   把任务投递给 worker（`PostThreadMessageW`），绝不阻塞，否则 Windows 会静默摘钩。
//! - `capture`：worker 里执行「备份剪贴板 → SendInput Ctrl+C → 等序号变化 → 读取 → 恢复」。
//! - `panel`：预创建的无边框置顶浮层，按光标物理坐标定位并钳制到显示器工作区。
//!
//! 隐私：取词得到的原文只在内存与浮层事件之间流转，不落盘、不进日志；日志只记字数。
//! 与 `clipboard.rs` 的关系：取词期间置 `SUPPRESSED`，watcher 看到后只同步序号、不读正文，
//! 避免「自己模拟的 Ctrl+C」被当成新复制内容再翻一遍。

pub mod capture;
pub mod panel;

#[cfg(windows)]
pub mod hook;

/// 非 Windows 保留空实现，保证 crate 可编译。
#[cfg(not(windows))]
pub mod hook {
    use tauri::AppHandle;

    pub fn spawn(_app: AppHandle) {}
    pub fn reload(_app: &AppHandle) {}
    pub(crate) fn request_capture(_delay_ms: u32, _quiet: bool) {}
}

use crate::logging;
use crate::state::AppState;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

/// 取词期间为真：`clipboard.rs` 的轮询循环据此跳过本轮并推进序号。
static SUPPRESSED: AtomicBool = AtomicBool::new(false);
/// 连续划词只保留最后一次结果，旧请求作废。
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// 最近一次划词取到的原文 + 时间。剪贴板链路据此去重：
/// 拖选后用户再自己按 Ctrl+C，内容与刚取的一样，不该再翻一遍、再弹一次浮层。
static LAST_GRAB: OnceLock<Mutex<Option<(String, Instant)>>> = OnceLock::new();
/// 去重窗口：超过这个时间就不再认为是「同一次操作」
const GRAB_DEDUPE: Duration = Duration::from_secs(5);

fn last_grab() -> &'static Mutex<Option<(String, Instant)>> {
    LAST_GRAB.get_or_init(|| Mutex::new(None))
}

fn remember_grab(text: &str) {
    if let Ok(mut g) = last_grab().lock() {
        *g = Some((text.to_string(), Instant::now()));
    }
}

/// 剪贴板读到的新内容是否就是刚刚划词取到的同一段（用于去重）
pub(crate) fn grab_was_recent(text: &str) -> bool {
    last_grab()
        .lock()
        .map(|g| match g.as_ref() {
            Some((t, at)) => t == text && at.elapsed() < GRAB_DEDUPE,
            None => false,
        })
        .unwrap_or(false)
}

pub fn is_suppressed() -> bool {
    SUPPRESSED.load(Ordering::Relaxed)
}

/// RAII：guard 存活期间 watcher 让路，drop 后恢复。
pub(crate) struct SuppressGuard;

impl SuppressGuard {
    fn new() -> Self {
        SUPPRESSED.store(true, Ordering::SeqCst);
        Self
    }
}

impl Drop for SuppressGuard {
    fn drop(&mut self) {
        SUPPRESSED.store(false, Ordering::SeqCst);
    }
}

pub(crate) fn suppress_guard() -> SuppressGuard {
    SuppressGuard::new()
}

#[derive(Serialize, Clone, Debug)]
struct LoadingPayload {
    src: String,
}

#[derive(Serialize, Clone, Debug)]
struct ResultPayload {
    src: String,
    dst: String,
}

#[derive(Serialize, Clone, Debug)]
struct ErrorPayload {
    message: String,
}

#[derive(Serialize, Clone, Debug)]
struct SkippedPayload {
    reason: &'static str,
    chars: usize,
}

#[derive(Default)]
struct Active {
    generation: u64,
    token: Option<CancellationToken>,
}

fn active() -> &'static Mutex<Active> {
    static ACTIVE: OnceLock<Mutex<Active>> = OnceLock::new();
    ACTIVE.get_or_init(|| Mutex::new(Active::default()))
}

fn current_generation() -> u64 {
    active().lock().map(|g| g.generation).unwrap_or(0)
}

/// 启动浮层与热键/钩子线程。在 `lib.rs` 的 setup 里调用一次。
pub fn setup(app: &AppHandle) {
    if let Err(e) = panel::ensure(app) {
        logging::warn(&e);
    }
    if let Some(win) = app.get_webview_window(panel::LABEL) {
        panel::attach_blur_hide(&win);
    }
    hook::spawn(app.clone());
}

/// 设置变更后重注册热键/钩子。
pub fn reload(app: &AppHandle) {
    hook::reload(app);
}

/// 隐藏浮层（Esc / 关闭按钮）。
pub fn hide(app: &AppHandle) {
    panel::hide(app);
}

/// worker 取到一次触发后调用：取词 → 过滤 → 翻译。
///
/// `quiet == true` 用于双击触发：双击在任意界面（资源管理器、标题栏、空白处）都会发生，
/// 取不到文字属于常态，不能每次都弹提示打断用户，只留日志。
pub(crate) fn run_capture(app: &AppHandle, quiet: bool) {
    let cfg = app.state::<AppState>().config().selection;
    if !cfg.enabled {
        return;
    }
    match capture::grab(&cfg) {
        Ok(capture::Grab::Got(text)) => {
            // 记下来给剪贴板链路去重：用户拖选后自己再按 Ctrl+C 时不该重翻
            remember_grab(&text);
            start_translate(app, text)
        }
        Ok(capture::Grab::Skipped(reason, chars)) => {
            // 光标/焦点落在自身窗口、或功能关闭时，静默；其余情况给用户一个提示
            if reason != "self" && reason != "disabled" && reason != "unsupported" {
                logging::info(&format!("划词跳过：{reason}（{chars} 字）"));
                if !quiet {
                    let _ = app.emit("selection://skipped", SkippedPayload { reason, chars });
                }
            }
        }
        Err(e) => {
            if quiet {
                logging::info(&format!("双击取词未命中: {e}"));
            } else {
                logging::warn(&format!("划词取词失败: {e}"));
                let _ = app.emit("selection://error", ErrorPayload { message: e });
            }
        }
    }
}

fn start_translate(app: &AppHandle, text: String) {
    let cfg = app.state::<AppState>().config();
    let to = crate::text::lang::normalize(&cfg.to);
    if let Some(detected) = crate::text::lang::detect_display(&text) {
        if detected == to {
            logging::info(&format!("划词内容判定为{detected}，与目标语言相同，已跳过"));
            let _ = app.emit(
                "selection://skipped",
                SkippedPayload {
                    reason: "same_language",
                    chars: text.chars().count(),
                },
            );
            return;
        }
    }

    let gen = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let token = CancellationToken::new();
    {
        let Ok(mut a) = active().lock() else {
            return;
        };
        if let Some(prev) = a.token.take() {
            prev.cancel();
        }
        a.generation = gen;
        a.token = Some(token.clone());
    }

    let _ = app.emit(
        "selection://loading",
        LoadingPayload { src: text.clone() },
    );
    panel::show_at_cursor(app);

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let cfg = app.state::<AppState>().config();
        match crate::jobs::clipboard::run(&cfg, &text, &token).await {
            Ok(dst) => {
                // 请求期间又划了新的 → 这份结果已过期，丢掉
                if token.is_cancelled() || current_generation() != gen {
                    return;
                }
                logging::info(&format!("划词翻译完成 {} 字", dst.chars().count()));
                let _ = app.emit("selection://result", ResultPayload { src: text, dst });
            }
            Err(e) if e == "已取消" => {}
            Err(e) => {
                logging::warn(&format!("划词翻译失败: {e}"));
                let _ = app.emit("selection://error", ErrorPayload { message: e });
            }
        }

        if let Ok(mut a) = active().lock() {
            if a.generation == gen {
                a.token = None;
            }
        }
    });
}
