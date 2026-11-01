pub mod clipboard;
pub mod commands;
pub mod jobs;
pub mod logging;
pub mod net;
pub mod paths;
pub mod providers;
pub mod state;
pub mod store;
pub mod text;
pub mod webview2;
pub mod window_ctl;

use tauri::Manager;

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

            // 窗口几何 / 置顶要在首帧之前还原，否则会先闪一下中置再跳走
            window_ctl::restore(app.handle());
            window_ctl::spawn(app.handle().clone());
            clipboard::spawn(app.handle().clone());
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
            commands::editor::editor_read,
            commands::editor::editor_segment,
            commands::editor::editor_translate_one,
            commands::editor::editor_export,
        ])
        .run(tauri::generate_context!())
        .expect("应用启动失败");
}
