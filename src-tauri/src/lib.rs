pub mod bridge;
pub mod mcp;
pub mod clipboard;
pub mod commands;
pub mod jobs;
pub mod logging;
pub mod net;
pub mod paths;
pub mod providers;
pub mod selection;
pub mod state;
pub mod store;
pub mod text;
pub mod tray;
pub mod webview2;
pub mod window_ctl;

use tauri::Manager;

/// 主窗口点关闭按钮 → 隐藏到系统托盘（任务栏不留窗口），不退出进程。
///
/// 真正的退出入口是托盘菜单（`tray::setup`），那里会把 `tray::quitting()` 置真；
/// 想把它叫回前台：左键点托盘图标，或再启动一次程序（单实例插件会 show 出来）。
fn track_close(app: &tauri::AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let handle = win.clone();
    win.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            if tray::quitting() {
                return;
            }
            api.prevent_close();
            // hide 而不是 minimize：minimize 会在任务栏留一个按钮，hide 后只剩托盘图标
            let _ = handle.hide();
            logging::info("窗口关闭被拦截：已收进系统托盘（退出请用托盘菜单）");
        }
    });
}

pub fn run() {
    if let Err(e) = paths::ensure_dirs() {
        eprintln!("[paths] 创建数据目录失败: {e}");
    }

    tauri::Builder::default()
        // 单实例必须最先注册：第二次启动直接把已有窗口提到前台
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(state::AppState::new())
        .setup(|app| {
            logging::init(app.handle().clone());
            let st = app.state::<state::AppState>();
            if !st.decrypt_failures.is_empty() {
                logging::warn(&format!(
                    "以下密钥解密失败，需用户重填: {}",
                    st.decrypt_failures.join(", ")
                ));
            }
            logging::info(&format!(
                "应用启动，配置目录 {}",
                paths::app_dir().to_string_lossy()
            ));

            // 主窗口在 tauri.conf 里是 `visible: false` 创建的：先还原几何/置顶再显示。
            // 顺序不能反——窗口一旦显示，用户就会看到它在默认中置尺寸上停一瞬再跳到存档值。
            window_ctl::restore(app.handle());
            if let Some(win) = app.get_webview_window("main") {
                if let Err(e) = win.show() {
                    logging::warn(&format!("显示主窗口失败: {e}"));
                }
                let _ = win.set_focus();
            }
            window_ctl::spawn(app.handle().clone());
            // 关闭只最小化，真正退出走托盘菜单
            track_close(app.handle());
            tray::setup(app.handle())?;
            clipboard::spawn(app.handle().clone());
            // 划词：预创建浮层 + 启动热键/钩子线程（未启用时线程空转，不注册任何东西）
            selection::setup(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::config::config_load,
            commands::config::config_save,
            commands::config::config_import_preview,
            commands::config::config_import,
            commands::config::config_dismiss_legacy,
            commands::window::window_apply,
            commands::clipboard::clipboard_set_paused,
            commands::selection::selection_apply,
            commands::selection::selection_hide,
            commands::selection::selection_copy,
            commands::selection::popup_replace,
            commands::logs::logs_tail,
            commands::logs::logs_open_dir,
            commands::models::models_list,
            commands::models::languages_list,
            commands::models::connection_test,
            commands::models::openai_probe,
            commands::translate::translate_start,
            commands::translate::translate_cancel,
            commands::files::file_read,
            commands::files::file_write,
            commands::files::path_open,
            commands::files::path_reveal,
            commands::files::desktop_report_path,
            commands::batch::batch_scan,
            commands::batch::batch_start,
            commands::batch::batch_pause,
            commands::batch::batch_resume,
            commands::batch::batch_cancel,
            commands::batch::batch_rows,
            commands::batch::batch_active,
            commands::bridge::bridge_doc,
            commands::editor::editor_read,
            commands::editor::editor_segment,
            commands::editor::editor_translate_one,
            commands::editor::editor_export,
        ])
        .run(tauri::generate_context!())
        .expect("应用启动失败");
}
