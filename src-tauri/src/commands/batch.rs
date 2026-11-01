use crate::jobs::batch::{self, BatchReq, BatchRow, BatchShared, FileEntry};
use crate::state::AppState;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, State};
use tokio_util::sync::CancellationToken;

static NEXT_JOB: AtomicU64 = AtomicU64::new(1);

/// 扫描目录或文件清单，返回待处理条目（含字符数与 token 估算）
#[tauri::command]
pub fn batch_scan(inputs: Vec<String>) -> Vec<FileEntry> {
    let paths = batch::collect(&inputs);
    batch::entries_of(&paths)
}

#[tauri::command]
pub async fn batch_start(
    app: AppHandle,
    state: State<'_, AppState>,
    req: BatchReq,
) -> Result<u64, String> {
    let cfg = state.config();
    // 提前校验后端，避免开了队列才发现密钥缺失
    crate::providers::resolve(&cfg, &req.backend)?;

    let job = NEXT_JOB.fetch_add(1, Ordering::SeqCst);
    let shared = Arc::new(BatchShared {
        job,
        paused: AtomicBool::new(false),
        notify: tokio::sync::Notify::new(),
        cancel: CancellationToken::new(),
        rows: Mutex::new(Vec::new()),
        done: AtomicUsize::new(0),
        total: AtomicUsize::new(0),
    });
    batch::register(shared.clone());

    let app_out = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = batch::run(app_out.clone(), shared.clone(), cfg, req).await;
        if let Err(e) = result {
            crate::logging::error(&format!("批量任务失败 job={job}: {e}"));
            let _ = tauri::Emitter::emit(
                &app_out,
                "batch://error",
                serde_json::json!({ "job": job, "message": e }),
            );
        }
        batch::unregister(job);
    });

    Ok(job)
}

#[tauri::command]
pub fn batch_pause(job: u64) -> bool {
    match batch::get(job) {
        Some(s) => {
            s.paused.store(true, Ordering::Relaxed);
            true
        }
        None => false,
    }
}

#[tauri::command]
pub fn batch_resume(job: u64) -> bool {
    match batch::get(job) {
        Some(s) => {
            s.paused.store(false, Ordering::Relaxed);
            s.notify.notify_waiters();
            true
        }
        None => false,
    }
}

#[tauri::command]
pub fn batch_cancel(job: u64) -> bool {
    match batch::get(job) {
        Some(s) => {
            s.cancel.cancel();
            s.paused.store(false, Ordering::Relaxed);
            s.notify.notify_waiters();
            true
        }
        None => false,
    }
}

#[tauri::command]
pub fn batch_rows(job: u64) -> Vec<BatchRow> {
    batch::get(job)
        .map(|s| s.rows_snapshot())
        .unwrap_or_default()
}
