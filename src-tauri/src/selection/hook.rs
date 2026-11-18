//! 全局热键 + 低级鼠标钩子。
//!
//! 两条线程：
//! - hook 线程：`RegisterHotKey` + `SetWindowsHookExW(WH_MOUSE_LL)` + `GetMessageW` 消息循环。
//! - worker 线程：收到触发后 sleep（等按键释放/松手稳定）再取词。
//!
//! 低级鼠标钩子的回调必须极快返回，否则 Windows 会静默摘钩；这里只做原子读写 +
//! `PostThreadMessageW`，不读剪贴板、不查窗口。

use crate::state::AppState;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const HOTKEY_ID: i32 = 1;
const WM_HOTKEY: u32 = 0x0312;
const WM_APP_RELOAD: u32 = 0x8001;
const WM_APP_TRIGGER: u32 = 0x8002;
/// 热键触发后等用户松开按键，避免 Ctrl+C 被识别成 Ctrl+Alt+C
const HOTKEY_SETTLE_MS: u32 = 120;
/// 按住拖动超过 5px 才算划词（1px 抖动不算）
const DRAG_THRESHOLD_SQ: i32 = 25;
/// 双击两点之间的容差（像素，系统默认值见 SM_CXDOUBLECLK / SM_CYDOUBLECLK）
const DBLCLK_TOLERANCE: i32 = 4;

static APP: OnceLock<AppHandle> = OnceLock::new();
static HOOK_TID: AtomicU32 = AtomicU32::new(0);
static WORKER_TID: AtomicU32 = AtomicU32::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static AUTO_ON: AtomicBool = AtomicBool::new(false);
static AUTO_DELAY: AtomicU32 = AtomicU32::new(150);
static HOOK_HANDLE: AtomicUsize = AtomicUsize::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);
static STATE: AtomicI32 = AtomicI32::new(0);
static DOWN_X: AtomicI32 = AtomicI32::new(0);
static DOWN_Y: AtomicI32 = AtomicI32::new(0);
/// 本次按下来自 WM_LBUTTONDBLCLK（Windows 对双击第二下的改写）
static DBL_DOWN: AtomicBool = AtomicBool::new(false);
/// 上一次「单击松开」的时间戳（0 表示无），用于兜底判定双击
static LAST_UP_TIME: AtomicU32 = AtomicU32::new(0);
static LAST_UP_X: AtomicI32 = AtomicI32::new(0);
static LAST_UP_Y: AtomicI32 = AtomicI32::new(0);
/// 系统双击时限（GetDoubleClickTime），取不到时按 500ms
static DBLCLK_MS: AtomicU32 = AtomicU32::new(500);
/// 上一次注册失败的快捷键；同一快捷键连续失败只向前端提示一次
static LAST_FAIL: Mutex<Option<String>> = Mutex::new(None);

/// 热键注册结果；失败时前端弹提示，否则用户改了热键不知道没生效
#[derive(serde::Serialize, Clone, Debug)]
struct HotkeyStatePayload {
    ok: bool,
    spec: String,
}

pub fn spawn(app: AppHandle) {
    let _ = APP.set(app.clone());
    let cfg = app.state::<AppState>().config().selection;
    ENABLED.store(cfg.enabled, Ordering::SeqCst);
    AUTO_ON.store(cfg.auto_on_select, Ordering::SeqCst);
    AUTO_DELAY.store(cfg.auto_delay_ms, Ordering::SeqCst);

    let worker_app = app.clone();
    std::thread::spawn(move || worker_loop(worker_app));
    std::thread::spawn(hook_loop);
}

pub fn reload(_app: &AppHandle) {
    let tid = HOOK_TID.load(Ordering::SeqCst);
    if tid == 0 {
        return;
    }
    // SAFETY: 只投递一条自定义消息，不传指针
    unsafe {
        PostThreadMessageW(tid, WM_APP_RELOAD, 0, 0);
    }
}

/// `quiet == true`：取不到内容时不弹提示（双击在任意界面都会触发，失败属常态）。
pub(crate) fn request_capture(delay_ms: u32, quiet: bool) {
    let tid = WORKER_TID.load(Ordering::SeqCst);
    if tid == 0 {
        return;
    }
    // SAFETY: 只投递一条自定义消息，只传毫秒数与 quiet 标志
    unsafe {
        PostThreadMessageW(tid, WM_APP_TRIGGER, delay_ms as usize, quiet as isize);
    }
}

fn worker_loop(app: AppHandle) {
    unsafe {
        WORKER_TID.store(GetCurrentThreadId(), Ordering::SeqCst);
        // 先把消息队列建起来，否则 hook 线程的 PostThreadMessageW 会失败
        let mut msg: Msg = std::mem::zeroed();
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 0);

        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message != WM_APP_TRIGGER {
                continue;
            }
            // 上一次取词还没结束就丢弃这次的排队触发，避免同一段文字连翻多次
            if BUSY.swap(true, Ordering::SeqCst) {
                continue;
            }
            std::thread::sleep(Duration::from_millis(msg.w_param as u64));
            super::run_capture(&app, msg.l_param != 0);
            BUSY.store(false, Ordering::SeqCst);
        }
    }
}

fn hook_loop() {
    unsafe {
        HOOK_TID.store(GetCurrentThreadId(), Ordering::SeqCst);
        let mut msg: Msg = std::mem::zeroed();
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 0);
        reapply();

        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            match msg.message {
                WM_HOTKEY => request_capture(HOTKEY_SETTLE_MS, false),
                WM_APP_RELOAD => reapply(),
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

/// 在 hook 线程上执行：撤掉旧热键/钩子，按当前配置重新注册。
unsafe fn reapply() {
    let Some(app) = APP.get() else {
        return;
    };
    let cfg = app.state::<AppState>().config().selection;
    ENABLED.store(cfg.enabled, Ordering::SeqCst);
    AUTO_ON.store(cfg.auto_on_select, Ordering::SeqCst);
    AUTO_DELAY.store(cfg.auto_delay_ms, Ordering::SeqCst);

    // 双击时限跟随系统设置（控制面板里的双击速度），读不到就用 500ms 兜底
    let dbl = GetDoubleClickTime();
    DBLCLK_MS.store(if dbl > 0 { dbl } else { 500 }, Ordering::SeqCst);

    UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
    let mut registered = false;
    if cfg.enabled {
        match parse_hotkey(&cfg.hotkey) {
            Some((mods, vk)) => {
                if RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, mods | MOD_NOREPEAT, vk) == 0 {
                    crate::logging::warn(&format!(
                        "划词热键注册失败（可能被其它程序占用）：{}",
                        cfg.hotkey
                    ));
                } else {
                    registered = true;
                }
            }
            None => crate::logging::warn(&format!("划词热键格式无效：{}", cfg.hotkey)),
        }
    }

    // 注册失败发事件让前端弹提示；同一快捷键连续失败（如改其它设置触发 reapply）不重复弹。
    // cfg 是配置克隆，到这里借用已结束，锁已释放，emit 不会再碰 config 锁。
    if cfg.enabled && !registered {
        let spec = cfg.hotkey.clone();
        let mut last = LAST_FAIL.lock().unwrap_or_else(|e| e.into_inner());
        if last.as_deref() != Some(spec.as_str()) {
            *last = Some(spec.clone());
            if let Some(app) = APP.get() {
                let _ = app.emit("selection://hotkey", HotkeyStatePayload { ok: false, spec });
            }
        }
    } else if registered {
        *LAST_FAIL.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    let want_hook = cfg.enabled && cfg.auto_on_select;
    let current = HOOK_HANDLE.load(Ordering::SeqCst);
    if want_hook && current == 0 {
        let hook = SetWindowsHookExW(
            WH_MOUSE_LL,
            Some(mouse_proc),
            GetModuleHandleW(std::ptr::null()),
            0,
        );
        if hook.is_null() {
            crate::logging::warn("安装全局鼠标钩子失败");
        } else {
            HOOK_HANDLE.store(hook as usize, Ordering::SeqCst);
        }
    } else if !want_hook && current != 0 {
        UnhookWindowsHookEx(current as *mut std::ffi::c_void);
        HOOK_HANDLE.store(0, Ordering::SeqCst);
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: usize, lparam: isize) -> isize {
    if code >= 0 && ENABLED.load(Ordering::Relaxed) && AUTO_ON.load(Ordering::Relaxed) {
        let msg = wparam as u32;
        match msg {
            // Windows 把双击的第二下改发 WM_LBUTTONDBLCLK，两种都当“按下”处理，
            // 否则双击的第二下根本进不了下面的松开分支。
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if let Some((x, y)) = point(lparam) {
                    DOWN_X.store(x, Ordering::Relaxed);
                    DOWN_Y.store(y, Ordering::Relaxed);
                }
                DBL_DOWN.store(msg == WM_LBUTTONDBLCLK, Ordering::Relaxed);
                STATE.store(1, Ordering::Relaxed);
            }
            WM_MOUSEMOVE => {
                if STATE.load(Ordering::Relaxed) == 1 {
                    if let Some((x, y)) = point(lparam) {
                        let dx = x - DOWN_X.load(Ordering::Relaxed);
                        let dy = y - DOWN_Y.load(Ordering::Relaxed);
                        if dx * dx + dy * dy > DRAG_THRESHOLD_SQ {
                            STATE.store(2, Ordering::Relaxed);
                        }
                    }
                }
            }
            WM_LBUTTONUP => {
                let state = STATE.swap(0, Ordering::Relaxed);
                let dbl_down = DBL_DOWN.swap(false, Ordering::Relaxed);
                if state == 2 {
                    // 拖选结束，清掉单击时间戳，避免紧接着的一下被误判成双击
                    LAST_UP_TIME.store(0, Ordering::Relaxed);
                    request_capture(AUTO_DELAY.load(Ordering::Relaxed), false);
                } else if state == 1 {
                    // 双击选词。主判据是 DBLCLK 消息；个别环境下低级钩子只给两串普通
                    // DOWN/UP，所以再用「两次快击落在同一点」兜底。
                    let now = time_of(lparam);
                    let prev = LAST_UP_TIME.load(Ordering::Relaxed);
                    let last_x = LAST_UP_X.load(Ordering::Relaxed);
                    let last_y = LAST_UP_Y.load(Ordering::Relaxed);
                    let (cx, cy) = point(lparam).unwrap_or((last_x, last_y));
                    let quick = prev != 0
                        && now.wrapping_sub(prev) <= DBLCLK_MS.load(Ordering::Relaxed);
                    let same_spot = (cx - last_x).abs() <= DBLCLK_TOLERANCE
                        && (cy - last_y).abs() <= DBLCLK_TOLERANCE;

                    if dbl_down || (quick && same_spot) {
                        // 清掉时间戳：三击的第三下不重复触发
                        LAST_UP_TIME.store(0, Ordering::Relaxed);
                        LAST_UP_X.store(cx, Ordering::Relaxed);
                        LAST_UP_Y.store(cy, Ordering::Relaxed);
                        request_capture(AUTO_DELAY.load(Ordering::Relaxed), true);
                    } else {
                        LAST_UP_TIME.store(now, Ordering::Relaxed);
                        LAST_UP_X.store(cx, Ordering::Relaxed);
                        LAST_UP_Y.store(cy, Ordering::Relaxed);
                    }
                }
            }
            _ => {}
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe fn point(lparam: isize) -> Option<(i32, i32)> {
    if lparam == 0 {
        return None;
    }
    let ms = &*(lparam as *const MsllHookStruct);
    Some((ms.pt.x, ms.pt.y))
}

/// 鼠标事件自带的毫秒时间戳（开机以来），用来判定两次点击是否够快。
unsafe fn time_of(lparam: isize) -> u32 {
    if lparam == 0 {
        return 0;
    }
    (*(lparam as *const MsllHookStruct)).time
}

/// "Alt+Q" / "Ctrl+Shift+T" / "F2" → (修饰键位, 虚拟键码)
fn parse_hotkey(spec: &str) -> Option<(u32, u32)> {
    let mut mods = 0u32;
    let mut vk = None;
    for part in spec.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" | "meta" | "super" | "cmd" => mods |= MOD_WIN,
            other => {
                if vk.is_some() {
                    return None; // 两个主键，非法
                }
                vk = Some(parse_key(other)?);
            }
        }
    }
    vk.map(|k| (mods, k))
}

fn parse_key(s: &str) -> Option<u32> {
    if s.len() == 1 {
        let c = s.chars().next()?;
        if c.is_ascii_alphabetic() {
            return Some(c.to_ascii_uppercase() as u32);
        }
        if c.is_ascii_digit() {
            return Some(c as u32);
        }
        // 常用标点的 VK 码，与前端录制控件约定的规范名一致
        return match c {
            '`' => Some(0xC0),
            '-' => Some(0xBD),
            '=' => Some(0xBB),
            '[' => Some(0xDB),
            ']' => Some(0xDD),
            '\\' => Some(0xDC),
            ';' => Some(0xBA),
            '\'' => Some(0xDE),
            ',' => Some(0xBC),
            '.' => Some(0xBE),
            '/' => Some(0xBF),
            _ => None,
        };
    }
    // 命名键
    if let Some(vk) = match s.to_ascii_lowercase().as_str() {
        "space" => Some(0x20),
        "tab" => Some(0x09),
        "enter" | "return" => Some(0x0D),
        "backspace" => Some(0x08),
        "esc" | "escape" => Some(0x1B),
        "left" => Some(0x25),
        "up" => Some(0x26),
        "right" => Some(0x27),
        "down" => Some(0x28),
        "pageup" => Some(0x21),
        "pagedown" => Some(0x22),
        "end" => Some(0x23),
        "home" => Some(0x24),
        "insert" => Some(0x2D),
        "delete" | "del" => Some(0x2E),
        _ => None,
    } {
        return Some(vk);
    }
    // F1~F24
    if let Some(rest) = s.strip_prefix('f') {
        if let Ok(n) = rest.parse::<u32>() {
            if (1..=24).contains(&n) {
                return Some(0x70 + n - 1);
            }
        }
    }
    None
}

const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_SHIFT: u32 = 0x0004;
const MOD_WIN: u32 = 0x0008;
const MOD_NOREPEAT: u32 = 0x4000;
const WH_MOUSE_LL: i32 = 14;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;

#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MsllHookStruct {
    pt: Point,
    mouse_data: u32,
    flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
struct Msg {
    hwnd: *mut std::ffi::c_void,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
    l_private: u32,
}

type HookProc = Option<unsafe extern "system" fn(i32, usize, isize) -> isize>;

#[link(name = "user32")]
extern "system" {
    fn RegisterHotKey(hwnd: *mut std::ffi::c_void, id: i32, modifiers: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: *mut std::ffi::c_void, id: i32) -> i32;
    fn GetMessageW(msg: *mut Msg, hwnd: *mut std::ffi::c_void, min: u32, max: u32) -> i32;
    fn PeekMessageW(
        msg: *mut Msg,
        hwnd: *mut std::ffi::c_void,
        min: u32,
        max: u32,
        remove: u32,
    ) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn PostThreadMessageW(id: u32, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn SetWindowsHookExW(
        id_hook: i32,
        proc: HookProc,
        hmod: *mut std::ffi::c_void,
        thread_id: u32,
    ) -> *mut std::ffi::c_void;
    fn UnhookWindowsHookEx(hook: *mut std::ffi::c_void) -> i32;
    fn CallNextHookEx(
        hook: *mut std::ffi::c_void,
        code: i32,
        w_param: usize,
        l_param: isize,
    ) -> isize;
    fn GetDoubleClickTime() -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
    fn GetModuleHandleW(name: *const u16) -> *mut std::ffi::c_void;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_hotkeys() {
        assert_eq!(parse_hotkey("Alt+Q"), Some((MOD_ALT, 'Q' as u32)));
        assert_eq!(
            parse_hotkey("ctrl+shift+t"),
            Some((MOD_CONTROL | MOD_SHIFT, 'T' as u32))
        );
        assert_eq!(parse_hotkey("F2"), Some((0, 0x71)));
        assert_eq!(parse_hotkey("Win+Alt+1"), Some((MOD_WIN | MOD_ALT, '1' as u32)));
    }

    #[test]
    fn parses_named_and_punct_keys() {
        // 命名键（与前端录制控件的规范名一一对应）
        assert_eq!(parse_hotkey("Ctrl+Space"), Some((MOD_CONTROL, 0x20)));
        assert_eq!(parse_hotkey("Alt+`"), Some((MOD_ALT, 0xC0)));
        assert_eq!(parse_hotkey("Ctrl+Shift+;"), Some((MOD_CONTROL | MOD_SHIFT, 0xBA)));
        assert_eq!(parse_hotkey("Alt+PageUp"), Some((MOD_ALT, 0x21)));
        assert_eq!(parse_hotkey("Ctrl+Alt+Up"), Some((MOD_CONTROL | MOD_ALT, 0x26)));
        assert_eq!(parse_hotkey("Alt+Delete"), Some((MOD_ALT, 0x2E)));
        // 大小写不敏感
        assert_eq!(parse_hotkey("ctrl+pagedown"), Some((MOD_CONTROL, 0x22)));
        // 依旧非法的输入
        assert_eq!(parse_hotkey("Alt+CapsLock"), None);
    }

    #[test]
    fn rejects_invalid_hotkeys() {
        assert_eq!(parse_hotkey(""), None);
        assert_eq!(parse_hotkey("Alt"), None);
        assert_eq!(parse_hotkey("Alt+Q+W"), None);
        assert_eq!(parse_hotkey("Alt+?"), None);
        assert_eq!(parse_hotkey("F25"), None);
    }
}
