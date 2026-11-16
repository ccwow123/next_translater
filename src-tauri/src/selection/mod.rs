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

use crate::clipboard;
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

/// 浮层当前展示内容对应的「替换目标」：取词/复制那一刻的前台窗口 + 是否可编辑。
/// 每次展示新内容都覆盖，天然随内容过期。
pub(crate) struct ReplaceTarget {
    pub hwnd: isize,
    pub editable: bool,
    pub at: Instant,
}

/// 目标的有效期：超过就要求重新取词（选中内容早就不是那一段了）
const TARGET_TTL: Duration = Duration::from_secs(60);

static TARGET: OnceLock<Mutex<Option<ReplaceTarget>>> = OnceLock::new();
/// 最近一个「属于别的进程」的前台窗口。点浮层时前台会变成我们自己，
/// 只能靠它记住源窗口是谁，替换前据此判断用户中途有没有切走。
static LAST_EXTERNAL_FG: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

fn target_slot() -> &'static Mutex<Option<ReplaceTarget>> {
    TARGET.get_or_init(|| Mutex::new(None))
}

/// 浮层当前展示的译文。「替换」只替换这一段，前端不传内容，
/// 避免前端传错或与后端记忆不一致。
static SHOWN_DST: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn shown_dst_slot() -> &'static Mutex<Option<String>> {
    SHOWN_DST.get_or_init(|| Mutex::new(None))
}

/// 浮层每次展示新译文时调用
pub(crate) fn set_shown_dst(text: &str) {
    if let Ok(mut g) = shown_dst_slot().lock() {
        *g = Some(text.to_string());
    }
}

fn shown_dst() -> Option<String> {
    shown_dst_slot().lock().ok().and_then(|g| g.clone())
}

/// 记录一次外部前台窗口（浮层可见期间由面板轮询周期调用）
pub(crate) fn note_external_foreground() {
    #[cfg(windows)]
    {
        if !capture::foreground_is_external() {
            return;
        }
        let hwnd = capture::foreground_window();
        if hwnd != 0 {
            LAST_EXTERNAL_FG.store(hwnd as i64, Ordering::Relaxed);
        }
    }
}

fn last_external_foreground() -> isize {
    LAST_EXTERNAL_FG.load(Ordering::Relaxed) as isize
}

/// 取词/复制成功时调用：记下替换目标（前台窗口 + caret 判定）
pub(crate) fn remember_target() -> bool {
    #[cfg(windows)]
    {
        note_external_foreground();
        let hwnd = capture::foreground_window();
        let editable = capture::caret_editable(hwnd);
        if let Ok(mut g) = target_slot().lock() {
            *g = Some(ReplaceTarget {
                hwnd,
                editable,
                at: Instant::now(),
            });
        }
        editable
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// 浮层要据此决定「替换」按钮能不能点：(可替换?, 不可替换的原因 key)
pub(crate) fn replace_state(app: &AppHandle) -> (bool, &'static str) {
    if !app.state::<AppState>().behavior().selection_replace {
        return (false, "disabled");
    }
    let editable = target_slot()
        .lock()
        .map(|g| g.as_ref().map(|t| t.editable).unwrap_or(false))
        .unwrap_or(false);
    if editable {
        (true, "")
    } else {
        (false, "not_editable")
    }
}

/// 替换浮层当前展示的那一段（命令入口：前端不传文本，避免两边不一致）
pub(crate) fn replace_shown(app: &AppHandle) -> Result<(), String> {
    let text = shown_dst().ok_or_else(|| "没有可替换的译文".to_string())?;
    replace_now(app, &text)
}

/// 把浮层当前展示的译文替换回源程序的选区。
///
/// 失败一律返回可读文案，由浮层就地显示；成功时后端发 `popup://replaced` 供状态栏留痕。
pub(crate) fn replace_now(app: &AppHandle, text: &str) -> Result<(), String> {
    #[cfg(not(windows))]
    {
        let _ = (app, text);
        Err("当前平台不支持替换".into())
    }

    #[cfg(windows)]
    {
        if text.is_empty() {
            return Err("没有可替换的译文".into());
        }
        if !app.state::<AppState>().behavior().selection_replace {
            return Err("已在设置中关闭「允许替换源文本」".into());
        }

        // 取走即作废：同一份译文只允许替换一次，重复点击会失败而不是粘两遍
        let target = target_slot()
            .lock()
            .map_err(|_| "内部状态异常".to_string())?
            .take()
            .ok_or_else(|| "没有可替换的目标，请重新划词".to_string())?;

        if target.at.elapsed() > TARGET_TTL {
            return Err("目标内容已过期，请重新划词后再替换".into());
        }
        if !target.editable {
            return Err("此处不可编辑（没有文本光标），无法替换".into());
        }
        // 点浮层时前台已经变成我们自己，只能拿「最近的外部前台窗口」比对
        if target.hwnd != 0 && last_external_foreground() != target.hwnd {
            return Err("窗口已切换，请重新划词后再替换".into());
        }

        let original = clipboard::read_text();
        let _guard = suppress_guard();
        // 顺序不能反：先标记再写，否则监控可能把译文当成新复制内容再翻一遍
        clipboard::set_last_output(text);
        if !clipboard::write_text(text) {
            return Err("写入剪贴板失败，无法替换".into());
        }

        // 焦点回不去就绝不发按键：Ctrl+V 会落到当前前台窗口上，可能改坏别处的文档
        capture::set_foreground(target.hwnd);
        // 让目标程序先真正拿到前台，再发按键
        std::thread::sleep(Duration::from_millis(60));
        let focus_ok = target.hwnd == 0 || capture::foreground_window() == target.hwnd;
        if focus_ok {
            capture::send_ctrl_v();
            // 粘贴是异步的，太早还原会让目标程序读到旧内容
            std::thread::sleep(Duration::from_millis(200));
        }

        // 还原在 guard 存活期间完成：否则监控会把「原剪贴板内容」当成新复制再翻一遍
        if let Some(original) = original.as_deref() {
            let _ = clipboard::write_text(original);
        }

        if !focus_ok {
            return Err("抢不回原窗口的焦点，已中止替换（文档未改动）".into());
        }

        logging::info(&format!(
            "已替换源文本 {} 字（Ctrl+Z 可撤销）",
            text.chars().count()
        ));
        let _ = app.emit("popup://replaced", ());
        Ok(())
    }
}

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
    /// 能否点「替换」改写源文本
    replaceable: bool,
    /// 不能替换时的原因 key："" / "disabled" / "not_editable"
    replace_block: &'static str,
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
            // 记下替换目标（此刻前台仍是源窗口，caret 判定才有意义）
            remember_target();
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
    // 浮层出现前先记一次源窗口：之后用户点浮层时前台会变成我们自己
    note_external_foreground();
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
                let (replaceable, replace_block) = replace_state(&app);
                // 「替换」只认后端记住的这段译文
                set_shown_dst(&dst);
                let _ = app.emit(
                    "selection://result",
                    ResultPayload {
                        src: text,
                        dst,
                        replaceable,
                        replace_block,
                    },
                );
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
