//! 任务登记表：每次翻译拿到一个自增 job id 与一个取消令牌。
//! 取消只在块边界生效，保证不会写出半块译文。

pub mod batch;
pub mod clipboard;
pub mod single;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use tokio_util::sync::CancellationToken;

#[derive(Default)]
pub struct JobRegistry {
    next: AtomicU64,
    tokens: Mutex<HashMap<u64, CancellationToken>>,
}

impl JobRegistry {
    pub fn create(&self) -> (u64, CancellationToken) {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let token = CancellationToken::new();
        if let Ok(mut g) = self.tokens.lock() {
            g.insert(id, token.clone());
        }
        (id, token)
    }

    pub fn cancel(&self, id: u64) -> bool {
        if let Ok(g) = self.tokens.lock() {
            if let Some(t) = g.get(&id) {
                t.cancel();
                return true;
            }
        }
        false
    }

    pub fn finish(&self, id: u64) {
        if let Ok(mut g) = self.tokens.lock() {
            g.remove(&id);
        }
    }

    pub fn active(&self) -> usize {
        self.tokens.lock().map(|g| g.len()).unwrap_or(0)
    }
}

static REGISTRY: OnceLock<JobRegistry> = OnceLock::new();

pub fn registry() -> &'static JobRegistry {
    REGISTRY.get_or_init(JobRegistry::default)
}

/// 正在跑的批量任务数。批量不走 `JobRegistry`（见 `.claude-docs/rust-core/README.md`），
/// 但剪贴板自动翻译要据此让路，所以单独记一份进程级计数。
static BUSY: AtomicUsize = AtomicUsize::new(0);

pub fn busy() -> usize {
    BUSY.load(Ordering::Relaxed)
}

/// RAII：批量任务期间让 `busy()` 加一，Drop 自动减一，
/// 提前 return / panic 都不会漏计数。
#[must_use = "BusyGuard 必须活到任务结束；写成 `let _ = ...acquire()` 会立刻 Drop，让路判定失效"]
pub struct BusyGuard(());

impl BusyGuard {
    pub fn acquire() -> Self {
        BUSY.fetch_add(1, Ordering::Relaxed);
        Self(())
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        // 先判零再减：入/出始终成对，这里只防御无符号下溢
        if BUSY.load(Ordering::Relaxed) > 0 {
            BUSY.fetch_sub(1, Ordering::Relaxed);
        }
    }
}
