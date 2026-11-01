use crate::jobs::{
    self,
    single::{self, ErrorPayload, TranslateReq},
};
use crate::providers;
use crate::state::AppState;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

#[derive(Serialize, Clone)]
struct CancelledPayload {
    job: u64,
}

#[tauri::command]
pub async fn translate_start(
    app: AppHandle,
    state: State<'_, AppState>,
    req: TranslateReq,
) -> Result<u64, String> {
    let cfg = state.config();
    // 先校验后端凭据，避免建了 job 才开始报错
    providers::resolve(&cfg, &req.backend)?;

    let (job, token) = jobs::registry().create();
    let app_out = app.clone();

    tauri::async_runtime::spawn(async move {
        match single::run(app_out.clone(), job, &cfg, req, token).await {
            Ok(done) => {
                let _ = app_out.emit("translate://done", done);
            }
            Err(e) if e == "已取消" => {
                let _ = app_out.emit("translate://cancelled", CancelledPayload { job });
            }
            Err(e) => {
                let _ = app_out.emit(
                    "translate://error",
                    ErrorPayload {
                        job,
                        message: e,
                    },
                );
            }
        }
        jobs::registry().finish(job);
    });

    Ok(job)
}

#[tauri::command]
pub fn translate_cancel(job: u64) -> bool {
    jobs::registry().cancel(job)
}
