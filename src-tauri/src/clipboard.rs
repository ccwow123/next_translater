//! 剪贴板监控：轮询序号，序号变了才真正打开剪贴板读文本。
//!
//! 隐私硬规则（`.claude-docs/SECURITY.md`）：内容只在内存里流转，
//! **绝不**落盘、**绝不**进日志；日志只允许出现字数与事件类型。
//!
//! 只读不写：用户已明确不需要「译文写回剪贴板」，所以这里没有
//! `SetClipboardData` / `GlobalAlloc`，也就不存在「自己写回又被自己监听到」的死循环。

use crate::jobs;
use crate::logging;
use crate::state::AppState;
use crate::text::lang;
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

/// 轮询间隔：`GetClipboardSequenceNumber` 只是一次寄存器读取，400ms 足够跟手
const TICK: Duration = Duration::from_millis(400);
/// 连续读不到就放弃这次变化（微信 / QQ 会用延迟渲染占住剪贴板）
const READ_RETRY_LIMIT: u32 = 3;
/// 太短的内容多半是误触（复制一个标点或一个字母），直接丢弃不进界面
const MIN_CHARS: usize = 2;
/// 新内容进来先等一下再翻：连续复制多段时只翻最后一段
const DEBOUNCE: Duration = Duration::from_millis(250);

#[derive(Serialize, Clone, Debug)]
struct TextPayload {
    text: String,
    chars: usize,
}

#[derive(Serialize, Clone, Debug)]
struct TranslatedPayload {
    src: String,
    dst: String,
}

#[derive(Serialize, Clone, Debug)]
struct ErrorPayload {
    message: String,
}

#[derive(Serialize, Clone, Debug)]
struct SkippedPayload {
    /// `too_long` / `same_language` / `busy`
    reason: &'static str,
    chars: usize,
    /// 同语言跳过时带上判定结果（显示名），其余为空串
    detail: String,
}

/// 过滤判定：纯函数，便于单测
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Accept(String),
    /// 静默丢弃：空、与上次相同、太短
    Ignore,
    /// 需要告诉用户（超长）
    TooLong(usize),
}

pub fn judge(text: &str, max_chars: usize, last: Option<&str>) -> Verdict {
    let t = text.trim();
    if t.is_empty() {
        return Verdict::Ignore;
    }
    if last == Some(t) {
        return Verdict::Ignore;
    }
    let chars = t.chars().count();
    if chars > max_chars {
        return Verdict::TooLong(chars);
    }
    if chars < MIN_CHARS {
        return Verdict::Ignore;
    }
    Verdict::Accept(t.to_string())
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

/// 新一轮复制就作废上一轮：慢的那个请求没必要跑完
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn current_generation() -> u64 {
    active().lock().map(|g| g.generation).unwrap_or(0)
}

/// 上一次自动翻译的产物。翻译页的「复制译文」会把剪贴板改成它，
/// 不挡这一层就会把自己刚翻出来的文字再翻回去（既费钱又改坏内容）。
fn last_output() -> &'static Mutex<Option<String>> {
    static LAST_OUT: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    LAST_OUT.get_or_init(|| Mutex::new(None))
}

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // 启动时先记一次序号且不发射：绝不把「启动前就在剪贴板里的旧内容」翻一遍
        let mut last_seq = sequence();
        let mut last_text: Option<String> = None;
        let mut retries = 0u32;
        // 正在重试的序号：换了序号就重新开始计数，别让上一条的失败拖累这一条
        let mut pending: Option<u32> = None;
        let mut tick = tokio::time::interval(TICK);

        loop {
            tick.tick().await;

            let state = app.state::<AppState>();
            let b = state.behavior();
            if !b.clipboard_watch || state.clipboard_paused() {
                // 关着的时候也要跟住序号：否则打开开关的一瞬间会把「关着期间
                // 复制的旧内容」当成新内容翻译一次（用户明确要求不回头翻）
                last_seq = sequence();
                retries = 0;
                pending = None;
                continue;
            }

            let seq = sequence();
            if seq == 0 || seq == last_seq {
                continue;
            }
            if pending != Some(seq) {
                pending = Some(seq);
                retries = 0;
            }
            let Some(text) = read_text() else {
                // 不写回 last_seq，下一轮重试；连续失败才放弃这次变化
                retries += 1;
                if retries >= READ_RETRY_LIMIT {
                    last_seq = seq;
                    retries = 0;
                    pending = None;
                    logging::warn("剪贴板被其它程序占用，本次变化已放弃");
                }
                continue;
            };
            retries = 0;
            pending = None;
            last_seq = seq;

            let accepted = match judge(&text, b.clipboard_max_chars as usize, last_text.as_deref())
            {
                Verdict::Ignore => continue,
                Verdict::TooLong(n) => {
                    logging::info(&format!("剪贴板内容过长（{n} 字），已忽略"));
                    let _ = app.emit(
                        "clipboard://skipped",
                        SkippedPayload {
                            reason: "too_long",
                            chars: n,
                            detail: String::new(),
                        },
                    );
                    continue;
                }
                Verdict::Accept(t) => t,
            };

            let chars = accepted.chars().count();
            // 自己刚翻出来的文字被复制走：不进界面、不重翻
            if last_output()
                .lock()
                .map(|g| g.as_deref() == Some(accepted.as_str()))
                .unwrap_or(false)
            {
                logging::info(&format!("剪贴板内容与上次译文相同（{chars} 字），已忽略"));
                continue;
            }
            logging::info(&format!("读取剪贴板 {chars} 字"));
            last_text = Some(accepted.clone());
            let _ = app.emit(
                "clipboard://text",
                TextPayload {
                    text: accepted.clone(),
                    chars,
                },
            );

            if !b.clipboard_auto_translate {
                continue;
            }

            let to = lang::normalize(&state.config().to);
            if let Some(detected) = lang::detect_display(&accepted) {
                if detected == to {
                    logging::info(&format!("剪贴板内容判定为{detected}，与目标语言相同，已跳过"));
                    let _ = app.emit(
                        "clipboard://skipped",
                        SkippedPayload {
                            reason: "same_language",
                            chars,
                            detail: detected.to_string(),
                        },
                    );
                    continue;
                }
            }

            // 让路：翻译页手动翻译在跑（JobRegistry），或批量在跑（jobs::busy）
            if jobs::registry().active() > 0 || jobs::busy() > 0 {
                logging::info("已有翻译任务在跑，剪贴板自动翻译本次让路");
                let _ = app.emit(
                    "clipboard://skipped",
                    SkippedPayload {
                        reason: "busy",
                        chars,
                        detail: String::new(),
                    },
                );
                continue;
            }

            start_translate(&app, accepted);
        }
    });
}

fn start_translate(app: &AppHandle, text: String) {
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

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(DEBOUNCE).await;
        // 去抖期间又复制了新内容 → 这一趟直接作废
        if token.is_cancelled() || current_generation() != gen {
            return;
        }

        let cfg = app.state::<AppState>().config();
        match jobs::clipboard::run(&cfg, &text, &token).await {
            Ok(dst) => {
                // 请求期间又复制了新内容 → 这份结果已经过期，丢掉，
                // 否则界面上会出现「新原文 + 旧译文」
                if token.is_cancelled() || current_generation() != gen {
                    return;
                }
                if let Ok(mut g) = last_output().lock() {
                    *g = Some(dst.clone());
                }
                logging::info(&format!("剪贴板翻译完成 {} 字", dst.chars().count()));
                let _ = app.emit(
                    "clipboard://translated",
                    TranslatedPayload { src: text, dst },
                );
            }
            Err(e) if e == "已取消" => {}
            Err(e) => {
                logging::warn(&format!("剪贴板自动翻译失败: {e}"));
                let _ = app.emit("clipboard://error", ErrorPayload { message: e });
            }
        }

        if let Ok(mut a) = active().lock() {
            if a.generation == gen {
                a.token = None;
            }
        }
    });
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    const CF_UNICODETEXT: u32 = 13;
    /// 读取上限（UTF-16 码元），防止异常句柄把循环拖死
    const MAX_UNITS: usize = 8_000_000;

    #[link(name = "user32")]
    extern "system" {
        fn GetClipboardSequenceNumber() -> u32;
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalLock(handle: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(handle: *mut c_void) -> i32;
        fn GlobalSize(handle: *mut c_void) -> usize;
    }

    pub fn sequence() -> u32 {
        // SAFETY: 无参数、无副作用，失败返回 0
        unsafe { GetClipboardSequenceNumber() }
    }

    pub fn read_text() -> Option<String> {
        // SAFETY: OpenClipboard / CloseClipboard 严格配对，handle 只在本函数内使用
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return None;
            }
            let out = read_locked();
            CloseClipboard();
            out
        }
    }

    unsafe fn read_locked() -> Option<String> {
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            return None;
        }
        let ptr = GlobalLock(handle) as *const u16;
        if ptr.is_null() {
            return None;
        }
        // 必须以实际分配大小为界：别家程序可能给出未以 NUL 结尾的句柄，
        // 只靠 MAX_UNITS 会读到块外
        let bytes = GlobalSize(handle);
        let limit = (bytes / 2).min(MAX_UNITS);
        if limit == 0 {
            GlobalUnlock(handle);
            return None;
        }
        let mut len = 0usize;
        while len < limit && *ptr.add(len) != 0 {
            len += 1;
        }
        let text = if len == 0 {
            String::new()
        } else {
            String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
        };
        GlobalUnlock(handle);
        Some(text)
    }
}

#[cfg(windows)]
fn sequence() -> u32 {
    win::sequence()
}

#[cfg(windows)]
fn read_text() -> Option<String> {
    win::read_text()
}

#[cfg(not(windows))]
fn sequence() -> u32 {
    0
}

#[cfg(not(windows))]
fn read_text() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_empty_and_duplicate() {
        assert_eq!(judge("", 8000, None), Verdict::Ignore);
        assert_eq!(judge("   \n\t", 8000, None), Verdict::Ignore);
        assert_eq!(judge("hello", 8000, Some("hello")), Verdict::Ignore);
    }

    #[test]
    fn trims_before_accepting() {
        assert_eq!(
            judge("  hello  ", 8000, None),
            Verdict::Accept("hello".into())
        );
    }

    #[test]
    fn drops_single_character_noise() {
        assert_eq!(judge("a", 8000, None), Verdict::Ignore);
        assert_eq!(judge("ab", 8000, None), Verdict::Accept("ab".into()));
    }

    #[test]
    fn reports_too_long_with_real_length() {
        let long = "x".repeat(30);
        assert_eq!(judge(&long, 10, None), Verdict::TooLong(30));
    }
}
