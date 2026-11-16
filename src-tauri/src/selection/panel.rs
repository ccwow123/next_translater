//! 划词浮层窗口：预创建 + 常驻隐藏，用时按光标定位。
//!
//! 预创建而不是每次新建：避免首帧白闪，也保证隐藏期间事件仍能被 webview 接收。

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const LABEL: &str = "selection";
pub const WIDTH: u32 = 380;
pub const HEIGHT: u32 = 220;

/// 创建后短时间内不要因为失焦而隐藏（避免 show 的瞬间被自己的 Focused(false) 收掉）。
const BLUR_GRACE_MS: u64 = 250;

fn epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

static SHOWN_MS: AtomicU64 = AtomicU64::new(0);

fn mark_shown() {
    SHOWN_MS.store(epoch().elapsed().as_millis() as u64, Ordering::SeqCst);
}

fn can_hide_now() -> bool {
    epoch().elapsed().as_millis() as u64 >= SHOWN_MS.load(Ordering::SeqCst) + BLUR_GRACE_MS
}

pub fn ensure(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(win) = app.get_webview_window(LABEL) {
        return Ok(win);
    }
    let win = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(PathBuf::from("index.html")))
        .title("划词翻译")
        .inner_size(WIDTH as f64, HEIGHT as f64)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(true)
        .visible(false)
        .build()
        .map_err(|e| format!("创建划词浮层失败: {e}"))?;
    // 浮层不再抢焦点，拿不到失焦事件，改由轮询「点到浮层外」来收起
    start_outside_click_watcher(app.clone());
    Ok(win)
}

pub fn hide(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.hide();
    }
}

pub fn show_at_cursor(app: &AppHandle) {
    // 窗口由 setup 预创建；worker 线程只读句柄并回主线程做写操作（与 window_ctl 同风格）
    let Some(win) = app.get_webview_window(LABEL) else {
        return;
    };
    let cursor = win::cursor_position().unwrap_or((0, 0));
    let work = win::work_area(cursor);
    // inner_size 是物理像素（已含 DPI 缩放），比逻辑宽高更准，避免高 DPI 下被裁掉一角
    let size = win
        .inner_size()
        .map(|s| (s.width, s.height))
        .unwrap_or((WIDTH, HEIGHT));
    let (x, y) = clamp_position(cursor, work, size);

    let handle = win.clone();
    let _ = win.run_on_main_thread(move || {
        let _ = handle.set_position(PhysicalPosition::new(x, y));
        // 关键：不激活显示。之前这里 set_focus() 会把焦点从用户的窗口抢到浮层上，
        // 导致正在输入的编辑器/文档失去焦点。
        if let Err(e) = show_without_activation(&handle) {
            crate::logging::warn(&format!("浮层不激活显示失败，退回普通显示: {e}"));
            let _ = handle.show();
        }
        // 失焦宽限期从真正 show 的时刻算起
        mark_shown();
    });
}

/// 显示但不激活窗口：临时挂 `WS_EX_NOACTIVATE` 再撤销，焦点始终留在用户原来的窗口。
///
/// 撤销必须是「显示之后立刻做」：窗口已经可见且没有激活，此时去掉样式不会触发激活，
/// 但用户之后点击浮层仍能正常拿到键盘（Esc 关闭、复制按钮都还能用）。
#[cfg(windows)]
fn show_without_activation(win: &WebviewWindow) -> Result<(), String> {
    let hwnd = win.hwnd().map(|h| h.0 as isize).map_err(|e| e.to_string())?;
    let style = win::ex_style(hwnd);
    win::set_ex_style(hwnd, style | win::WS_EX_NOACTIVATE);
    let shown = win.show().map_err(|e| e.to_string());
    win::set_ex_style(hwnd, style);
    shown
}

#[cfg(not(windows))]
fn show_without_activation(win: &WebviewWindow) -> Result<(), String> {
    win.show().map_err(|e| e.to_string())
}

/// 点击浮层外部即收起。浮层不激活后不会有 `Focused(false)` 事件，所以只能主动观察鼠标：
/// 每 60ms 看一次按键状态，检测到「新按下且光标在浮层矩形之外」就隐藏。
#[cfg(windows)]
fn start_outside_click_watcher(app: AppHandle) {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let mut was_down = false;
        let mut was_visible = false;
        loop {
            std::thread::sleep(Duration::from_millis(60));
            let Some(win) = app.get_webview_window(LABEL) else {
                continue;
            };
            let visible = win.is_visible().unwrap_or(false);
            // 浮层可见期间持续跟踪「源窗口」：替换前要确认用户没切走
            if visible {
                crate::selection::note_external_foreground();
            }
            let down = win::any_mouse_button_down();
            if visible && !was_visible {
                // 刚显示：本轮不判定，末尾统一把当前按键状态记成基线，
                // 避免触发划词的那一下顺手把浮层收掉
            } else if visible && down && !was_down {
                if let Ok(hwnd) = win.hwnd() {
                    if !win::cursor_inside(hwnd.0 as isize) {
                        let _ = win.hide();
                    }
                }
            }
            was_down = down;
            was_visible = visible;
        }
    });
}

#[cfg(not(windows))]
fn start_outside_click_watcher(_app: AppHandle) {}

/// 失焦自动隐藏。`on_window_event` 的回调必须 'static，所以克隆一份窗口句柄。
pub fn attach_blur_hide(win: &WebviewWindow) {
    // 闭包必须 'static，捕获独立克隆；外层只借用 `win` 调用注册方法
    let handle = win.clone();
    win.on_window_event(move |event| {
        if let tauri::WindowEvent::Focused(false) = event {
            if can_hide_now() {
                let _ = handle.hide();
            }
        }
    });
}

/// 纯函数：先放在光标右下，下方不够就翻到上方，最后整体钳进工作区。
/// `work = (x, y, width, height)`，全部为物理像素。
pub fn clamp_position(
    cursor: (i32, i32),
    work: (i32, i32, i32, i32),
    panel: (u32, u32),
) -> (i32, i32) {
    let (wx, wy, ww, wh) = work;
    let (pw, ph) = (panel.0 as i32, panel.1 as i32);
    const MARGIN: i32 = 8;
    const OFFSET_X: i32 = 12;
    const OFFSET_Y: i32 = 18;

    let mut x = cursor.0 + OFFSET_X;
    let mut y = cursor.1 + OFFSET_Y;

    // 光标下方放不下整块面板时翻到上方
    if y + ph > wy + wh - MARGIN {
        y = cursor.1 - ph - OFFSET_Y;
    }

    let max_x = (wx + ww - pw - MARGIN).max(wx + MARGIN);
    let max_y = (wy + wh - ph - MARGIN).max(wy + MARGIN);
    x = x.clamp(wx + MARGIN, max_x);
    y = y.clamp(wy + MARGIN, max_y);
    (x, y)
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
    }

    const MONITOR_DEFAULTTONEAREST: u32 = 2;
    const GWL_EXSTYLE: i32 = -20;
    /// 不激活窗口：显示/点击都不夺取焦点
    pub const WS_EX_NOACTIVATE: isize = 0x0800_0000;
    const VK_LBUTTON: i32 = 0x01;
    const VK_RBUTTON: i32 = 0x02;
    const VK_MBUTTON: i32 = 0x04;

    #[link(name = "user32")]
    extern "system" {
        fn GetCursorPos(pt: *mut Point) -> i32;
        fn MonitorFromPoint(pt: Point, flags: u32) -> *mut c_void;
        fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MonitorInfo) -> i32;
        fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn GetAsyncKeyState(vk: i32) -> i16;
    }

    pub fn ex_style(hwnd: isize) -> isize {
        // SAFETY: hwnd 由调用方从 tauri 窗口句柄取得
        unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) }
    }

    pub fn set_ex_style(hwnd: isize, value: isize) {
        // SAFETY: 同上，只写扩展样式位
        unsafe {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, value);
        }
    }

    pub fn any_mouse_button_down() -> bool {
        // SAFETY: GetAsyncKeyState 无副作用，最高位表示「当前是否按下」
        unsafe {
            [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
                .iter()
                .any(|vk| (GetAsyncKeyState(*vk) as u16 & 0x8000) != 0)
        }
    }

    pub fn cursor_inside(hwnd: isize) -> bool {
        let mut rect = Rect::default();
        let mut pt = Point::default();
        // SAFETY: 两个结构体都在本栈上，句柄由调用方保证有效
        unsafe {
            if GetWindowRect(hwnd, &mut rect) == 0 || GetCursorPos(&mut pt) == 0 {
                return false;
            }
        }
        pt.x >= rect.left && pt.x < rect.right && pt.y >= rect.top && pt.y < rect.bottom
    }

    pub fn cursor_position() -> Option<(i32, i32)> {
        let mut pt = Point::default();
        // SAFETY: pt 是本栈上的有效结构体
        if unsafe { GetCursorPos(&mut pt) } == 0 {
            return None;
        }
        Some((pt.x, pt.y))
    }

    pub fn work_area(cursor: (i32, i32)) -> (i32, i32, i32, i32) {
        let pt = Point {
            x: cursor.0,
            y: cursor.1,
        };
        // SAFETY: 结构体初始化完整，句柄只在本函数内使用
        unsafe {
            let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut info = MonitorInfo {
                cb_size: std::mem::size_of::<MonitorInfo>() as u32,
                rc_monitor: Rect::default(),
                rc_work: Rect::default(),
                dw_flags: 0,
            };
            if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
                return (0, 0, 1920, 1080);
            }
            let r = info.rc_work;
            (r.left, r.top, r.right - r.left, r.bottom - r.top)
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub fn cursor_position() -> Option<(i32, i32)> {
        None
    }

    pub fn work_area(_cursor: (i32, i32)) -> (i32, i32, i32, i32) {
        (0, 0, 1920, 1080)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_below_and_right_by_default() {
        let pos = clamp_position((100, 100), (0, 0, 1920, 1080), (WIDTH, HEIGHT));
        assert_eq!(pos, (112, 118));
    }

    #[test]
    fn flips_above_when_bottom_is_tight() {
        // 光标在底部，面板应翻到上方
        let pos = clamp_position((100, 1000), (0, 0, 1920, 1080), (WIDTH, HEIGHT));
        assert!(pos.1 < 1000);
        assert!(pos.1 >= 8);
    }

    #[test]
    fn clamps_into_work_area_near_edges() {
        // 右下角：x 被钳到工作区右边界；下方放不下，面板翻到光标上方
        let pos = clamp_position((1900, 1070), (0, 0, 1920, 1080), (WIDTH, HEIGHT));
        assert_eq!(pos.0, 1920 - WIDTH as i32 - 8);
        assert_eq!(pos.1, 1070 - HEIGHT as i32 - 18);
        assert!(pos.1 >= 8);
        assert!(pos.1 + HEIGHT as i32 <= 1080);
    }
}
