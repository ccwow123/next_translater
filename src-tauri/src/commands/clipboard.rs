use crate::logging;
use crate::state::AppState;
use tauri::State;

/// 状态栏的「临时暂停 / 恢复」：只作用于本次会话，不落盘。
///
/// 不返回 `Result`：这条命令永不该 reject（前端点了图标就必须静默生效）。
#[tauri::command]
pub fn clipboard_set_paused(state: State<'_, AppState>, paused: bool) {
    state.set_clipboard_paused(paused);
    logging::info(if paused {
        "剪贴板监控已临时暂停"
    } else {
        "剪贴板监控已恢复"
    });
}
