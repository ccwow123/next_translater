//! 系统托盘：主窗口关闭只是最小化，真正退出走托盘菜单。
//!
//! 左键点托盘图标 = 把主窗口叫回前台；右键 = 显示窗口 / 暂停剪贴板监控 / 退出。
//! 暂停是会话级状态（与状态栏那个按钮同源，都在 `AppState` 里），
//! 这里改完要发 `clipboard://paused`，否则状态栏显示会和实际相反。

use crate::state::AppState;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

/// 托盘「退出」置真：主窗口的 CloseRequested 据此放行，不再拦成最小化
static QUITTING: AtomicBool = AtomicBool::new(false);

/// 主窗口关闭时是否该放行（而不是拦成最小化）
pub fn quitting() -> bool {
    QUITTING.load(Ordering::SeqCst)
}

#[derive(Serialize, Clone, Debug)]
struct PausedPayload {
    paused: bool,
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "暂停剪贴板监控", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &pause, &quit])?;

    // 优先用窗口图标；开发模式下取不到就退回打包用的 32x32.png
    let icon = match app.default_window_icon() {
        Some(icon) => icon.clone(),
        None => tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))?,
    };

    let pause_item = pause.clone();
    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("自由翻译器")
        .menu(&menu)
        // 左键留给「显示窗口」，菜单只走右键
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "show" => show_main(app),
            "pause" => toggle_pause(app, &pause_item),
            "quit" => {
                QUITTING.store(true, Ordering::SeqCst);
                crate::logging::info("托盘：退出应用");
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

/// 把主窗口从最小化/隐藏状态叫回前台
pub fn show_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn toggle_pause(app: &AppHandle, item: &MenuItem<tauri::Wry>) {
    let st = app.state::<AppState>();
    let paused = !st.clipboard_paused();
    st.set_clipboard_paused(paused);

    let _ = item.set_text(if paused {
        "恢复剪贴板监控"
    } else {
        "暂停剪贴板监控"
    });
    crate::logging::info(if paused {
        "剪贴板监控已临时暂停（托盘）"
    } else {
        "剪贴板监控已恢复（托盘）"
    });
    // 托盘操作不经过前端，这里主动同步，免得状态栏还显示原来的状态
    let _ = app.emit("clipboard://paused", PausedPayload { paused });
}
