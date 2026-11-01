use crate::state::AppState;
use crate::window_ctl;
use serde::Deserialize;
use tauri::{AppHandle, State};

#[derive(Deserialize, Clone, Debug)]
pub struct WindowBehaviorReq {
    pub always_on_top: bool,
    pub auto_hide: bool,
    pub auto_hide_delay_ms: u32,
    pub auto_hide_strip_px: u32,
}

/// 图钉与设置页开关的即时生效入口（落盘仍由前端 400ms 防抖的 `config_save` 负责）。
///
/// 必须是 `async`：同步命令跑在主线程上，而 `window_ctl` 的轮询循环会阻塞等待
/// 主线程回包；两边同时持锁就会互等。
#[tauri::command]
pub async fn window_apply(
    app: AppHandle,
    state: State<'_, AppState>,
    req: WindowBehaviorReq,
) -> Result<(), String> {
    state.apply_window_behavior(
        req.always_on_top,
        req.auto_hide,
        req.auto_hide_delay_ms,
        req.auto_hide_strip_px,
    );
    window_ctl::apply_now(&app);
    Ok(())
}
