//! 取词：备份剪贴板 → 模拟 Ctrl+C → 等序号变化 → 读文本 → 恢复。
//!
//! 只在 worker 线程里同步执行，同一时刻最多一个取词任务。

use crate::clipboard;
use crate::store::schema::SelectionConfig;
use std::time::Duration;

pub enum Grab {
    Got(String),
    /// 没有可翻的内容：原因 + 字数（用于日志/提示）
    Skipped(&'static str, usize),
}

/// 取词轮询上限：绝大多数程序 20~60ms 内就会更新剪贴板，300ms 已经很宽裕。
#[cfg(windows)]
const WAIT: Duration = Duration::from_millis(300);

#[cfg(windows)]
pub fn grab(cfg: &SelectionConfig) -> Result<Grab, String> {
    if !cfg.enabled {
        return Ok(Grab::Skipped("disabled", 0));
    }
    // 焦点在自己窗口里（主窗口/浮层）就不要把用户自己的界面文字翻一遍
    if !win::foreground_is_external() {
        return Ok(Grab::Skipped("self", 0));
    }

    // 先备份，再抑制 watcher；两步顺序不能反：备份期间若 watcher 读到变化，用户本来也会看到
    let original = clipboard::read_text();
    let _guard = crate::selection::suppress_guard();

    let before = clipboard::sequence();
    win::send_ctrl_c();

    if !win::wait_sequence_change(before, WAIT) {
        if cfg.restore_clipboard {
            if let Some(original) = original.as_deref() {
                let _ = clipboard::write_text(original);
            }
        }
        return Err("没有取到选中文本（目标程序可能不允许复制）".into());
    }

    let grabbed = clipboard::read_text();
    if cfg.restore_clipboard {
        if let Some(original) = original.as_deref() {
            let _ = clipboard::write_text(original);
        }
    }

    let Some(text) = grabbed else {
        return Err("读取剪贴板失败".into());
    };
    Ok(accept(text, cfg.max_chars as usize))
}

#[cfg(not(windows))]
pub fn grab(_cfg: &SelectionConfig) -> Result<Grab, String> {
    Ok(Grab::Skipped("unsupported", 0))
}

/// 纯函数：修剪、限长、丢弃误触，便于单测。
fn accept(text: String, max: usize) -> Grab {
    let t = text.trim().to_string();
    let chars = t.chars().count();
    if chars > max {
        return Grab::Skipped("too_long", chars);
    }
    if chars < 2 {
        return Grab::Skipped("too_short", chars);
    }
    Grab::Got(t)
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::time::{Duration, Instant};

    const VK_CONTROL: u16 = 0x11;
    const VK_C: u16 = 0x43;
    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 0x0002;

    #[repr(C)]
    struct KeybdInput {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra_info: usize,
    }

    /// 与 Win32 `INPUT` 保持同尺寸：类型 + 4 字节对齐 + 24 字节 KEYBDINPUT + 8 字节
    /// 联合体尾部。总大小必须是 40（x64），否则 `SendInput` 会返回失败。
    #[repr(C)]
    struct Input {
        r#type: u32,
        _pad: u32,
        ki: KeybdInput,
        _tail: u64,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
        fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcessId() -> u32;
    }

    fn key(vk: u16, up: bool) -> Input {
        Input {
            r#type: INPUT_KEYBOARD,
            _pad: 0,
            ki: KeybdInput {
                w_vk: vk,
                w_scan: 0,
                dw_flags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dw_extra_info: 0,
            },
            _tail: 0,
        }
    }

    /// 当前焦点窗口是否属于别的进程（不是我们自己的界面）。
    pub fn foreground_is_external() -> bool {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return true;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            pid != GetCurrentProcessId()
        }
    }

    /// 按下并松开 Ctrl+C。调用方已等待过按键释放窗口期。
    pub fn send_ctrl_c() {
        let inputs = [
            key(VK_CONTROL, false),
            key(VK_C, false),
            key(VK_C, true),
            key(VK_CONTROL, true),
        ];
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<Input>() as i32,
            );
        }
    }

    /// 轮询剪贴板序号，直到变化或超时。
    pub fn wait_sequence_change(before: u32, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if crate::clipboard::sequence() != before {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_and_trims() {
        assert!(matches!(accept("  hello  ".into(), 100), Grab::Got(t) if t == "hello"));
    }

    #[test]
    fn rejects_too_short_and_too_long() {
        assert!(matches!(accept("a".into(), 100), Grab::Skipped("too_short", 1)));
        assert!(matches!(
            accept("toolong".into(), 3),
            Grab::Skipped("too_long", 7)
        ));
        assert!(matches!(accept("   ".into(), 100), Grab::Skipped("too_short", 0)));
    }
}
