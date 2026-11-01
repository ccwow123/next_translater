//! 任务登记表：每次翻译拿到一个自增 job id 与一个取消令牌。
//! 取消只在块边界生效，保证不会写出半块译文。

pub mod batch;
pub mod single;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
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
