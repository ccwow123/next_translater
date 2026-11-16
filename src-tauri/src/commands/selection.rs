//! 划词翻译的薄命令：设置即时生效、隐藏浮层、复制译文、替换源文本。

use crate::clipboard;
use crate::state::AppState;
use crate::store::schema::SelectionConfig;
use crate::{logging, selection};
use tauri::{AppHandle, State};

/// 设置变更后立刻重注册热键/钩子；落盘仍由前端 400ms 防抖的 `config_save` 负责。
#[tauri::command]
pub async fn selection_apply(
    app: AppHandle,
    state: State<'_, AppState>,
    config: SelectionConfig,
) -> Result<(), String> {
    state.apply_selection_behavior(config);
    selection::reload(&app);
    Ok(())
}

#[tauri::command]
pub fn selection_hide(app: AppHandle) {
    selection::hide(&app);
}

/// 用户点浮层的「复制译文」。写回后要通知监控：这是自己的产物，别再翻一遍。
#[tauri::command]
pub fn selection_copy(text: String) -> Result<(), String> {
    if text.is_empty() {
        return Ok(());
    }
    // 先标记再写：写和监控轮询是两条线，先写后标记会留下被自己重翻的窗口期
    clipboard::set_last_output(&text);
    if !clipboard::write_text(&text) {
        return Err("写入剪贴板失败".into());
    }
    logging::info(&format!("划词译文已复制 {} 字", text.chars().count()));
    Ok(())
}

/// 用户点浮层的「替换」：把译文粘回源程序的选区。
///
/// 无参：替换内容由后端记住（浮层当前展示的那一段），前端传文本容易与后端不一致。
/// 内部有约 260ms 的同步等待（等目标窗口拿到前台、等粘贴落地），
/// 因此丢到阻塞线程池，不占界面线程。
#[tauri::command]
pub async fn popup_replace(app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || selection::replace_shown(&app))
        .await
        .map_err(|e| format!("替换任务异常: {e}"))?
}
