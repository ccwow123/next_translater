use crate::jobs::batch::{self, BatchReq, BatchRow, BatchShared, FileEntry, OutOptions, Scanned};
use crate::state::AppState;
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, State};
use tokio_util::sync::CancellationToken;

static NEXT_JOB: AtomicU64 = AtomicU64::new(1);

/// 扫描选项：与 BatchReq 里同名参数保持一致，预检算出的译文落点才和真正跑批时一致
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ScanOptions {
    /// 目标语言，决定默认文件名后缀
    pub to: String,
    /// 空 = 内置扩展名白名单
    pub exts: Vec<String>,
    /// 命中任一路径段的目录名/文件名直接跳过
    pub excludes: Vec<String>,
    pub out: OutOptions,
}

/// 扫描目录或文件清单，返回待处理条目（含字符数、token 估算与译文落点预检）
#[tauri::command]
pub fn batch_scan(inputs: Vec<String>, options: Option<ScanOptions>) -> Vec<FileEntry> {
    let opts = options.unwrap_or_default();
    let to = if opts.to.trim().is_empty() {
        "中文".to_string()
    } else {
        crate::text::lang::normalize(&opts.to)
    };
    let items: Vec<Scanned> = batch::collect_opts(&inputs, &opts.exts, &opts.excludes);
    batch::entries_of(&items, &opts.out, &to)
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

/// 当前是否还有正在跑的批量任务；重开页面时用来决定要不要恢复视图
#[tauri::command]
pub fn batch_active() -> Option<u64> {
    batch::active_job()
}
