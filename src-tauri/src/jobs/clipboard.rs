//! 剪贴板单次翻译。
//!
//! 刻意**不走** `jobs/single.rs` 的流水线，也不占 `JobRegistry` 的 job id：
//! - 剪贴板内容都是短文本，一次 `translate_one` 就够（专用翻译 API 内部已按各家
//!   上限切段；LLM 类整段一次请求，所以下面按字数抬高 `max_tokens` 防截断），
//!   走 `preserve` 分块只会多出块边界与段落数校验的噪音；
//! - 事件必须走独立的 `clipboard://` 前缀，绝不污染翻译页的 `translate://` 状态机。
//!
//! 事件由调用方（`clipboard.rs` 的轮询循环）负责 emit，这里只返回结果。

use crate::providers::{self, TranslateOne};
use crate::store::schema::AppConfig;
use crate::text::{lang, prompt};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub async fn run(
    cfg: &AppConfig,
    text: &str,
    token: &CancellationToken,
) -> Result<String, String> {
    let target = providers::resolve(cfg, &cfg.backend)?;
    let from = lang::normalize(&cfg.from);
    let to = lang::normalize(&cfg.to);
    // 「自动检测」只能当源语言：目标语言为 auto 时后端不认，大模型也会退化成不遵循目标语言
    if to == lang::AUTO_LANG {
        return Err("目标语言不能是「自动检测」，请先把语言方向设成具体语言".into());
    }
    let system = prompt::system_for(&from, &to, &cfg.system);

    // LLM 类是整段一次请求，`max_tokens` 取用户配置与小文本估算的较大值：
    // 中文 1 字 ≈ 1 token，给 2 倍余量，封顶 16000，避免长段落被静默截断
    let chars = text.chars().count() as u32;
    let max_tokens = cfg.max_tokens.max(chars.saturating_mul(2).min(16_000));

    let mut last = String::new();
    for attempt in 0..=cfg.retry {
        if token.is_cancelled() {
            return Err("已取消".into());
        }
        match providers::translate_one(
            &target,
            TranslateOne {
                text,
                from: &from,
                to: &to,
                system: &system,
                max_tokens,
            },
        )
        .await
        {
            Ok(v) => return Ok(prompt::strip_fences(&v)),
            Err(e) => {
                last = e;
                if attempt < cfg.retry {
                    tokio::time::sleep(Duration::from_millis(400 * (attempt as u64 + 1))).await;
                }
            }
        }
    }
    Err(last)
}
