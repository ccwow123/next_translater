//! 对外调用桥：stdin 收 JSON 行，stdout 回 JSON 行。
//!
//! 定位：只做「字符串进、字符串出」，**完全不碰文件**，也不做任何格式判断。
//! 切分与拼回由外部程序负责——格式保护交给外部程序擅长的格式库，桥不猜结构。
//!
//! 密钥边界：外部程序只传后端 id（如 `custom:智谱`），桥自己读配置并用 DPAPI 解密，
//! 密钥始终不出现在管道里。
//!
//! 入口：`next-translater.exe --bridge`。`main.rs` 在**任何 Tauri 初始化之前**拦下这个参数，
//! 所以单实例插件不会介入，App 开着也能跑桥。
//!
//! 协议说明见 `BRIDGE_DOC`（编译期嵌入 `tools/BRIDGE.md`），设置页「Agent 接口」直接展示。

use crate::providers::{self, Target, TranslateOne};
use crate::store::{config, schema::AppConfig};
use crate::text::{lang, prompt};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Semaphore;

/// 协议说明全文。编译期嵌入，打包后无需外部文件。
pub const BRIDGE_DOC: &str = include_str!("../../tools/BRIDGE.md");

/// 命令行开关。命中即走桥模式，不初始化 Tauri。
pub const FLAG: &str = "--bridge";

/// 回包写入器：多任务并发写 stdout，靠这把锁保证每行完整不交织
pub(crate) struct Sink {
    out: Mutex<std::io::Stdout>,
}

impl Sink {
    pub(crate) fn new() -> Self {
        Self {
            out: Mutex::new(std::io::stdout()),
        }
    }

    /// 写一行并立刻 flush：管道默认全缓冲，不 flush 外部程序会死等
    pub(crate) fn send(&self, value: Value) {
        if let Ok(mut g) = self.out.lock() {
            let line = serde_json::to_string(&value).unwrap_or_else(|_| "{}".into());
            let _ = writeln!(g, "{line}");
            let _ = g.flush();
        }
    }
}

/// 握手时确定的会话参数，整个进程生命周期内不变
pub(crate) struct Session {
    pub(crate) target: Target,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) system: String,
    pub(crate) max_tokens: u32,
    pub(crate) retry: u32,
    /// 单段请求的整体超时。`net.rs` 只设了连接超时，没有总超时，
    /// 卡住的响应会让这段永远处于「已发出无回包」，必须在这里兜住。
    pub(crate) timeout: Duration,
    /// 同时调 API 的并发数
    pub(crate) sem: Arc<Semaphore>,
    /// 已提交但还没结束的段数上限（背压用），超了就不读下一行 stdin
    pub(crate) inflight: Arc<Semaphore>,
    /// 并行数被 QPS 上限钳制过（回给外部程序让它知道真实并发）
    pub(crate) quota_api: bool,
    /// 钳制后的真实并发数（回报给调用方）
    pub(crate) parallel: usize,
}

/// 把上下文拼进系统提示词，而不是拼进待翻文本——避免上下文被一起翻译
pub(crate) fn with_ctx(system: &str, ctx: &str) -> String {
    let ctx = ctx.trim();
    if ctx.is_empty() {
        return system.to_string();
    }
    format!("{system}\n\n以下是与待翻译文本相邻的原文，仅用于理解指代与术语，不要翻译它：\n{ctx}")
}

/// 独立的 stdin 读线程：读到的行经有界 channel 交给 async 主循环。
///
/// 为什么要单独开线程：async 主循环里不能做阻塞读；而且有界 channel 满时
/// 这个线程会被阻塞，管道随之填满，外部程序的 write 就会被反压住——
/// 这就是「外部程序猛发 10 万段」时不会把桥撑爆的机制。
pub(crate) fn stdin_reader(tx: tokio::sync::mpsc::Sender<String>) {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if tx.blocking_send(line).is_err() {
            break;
        }
    }
}

/// 在飞计数守卫：无论从哪条路径返回（含提前 break / panic），
/// 析构时都会把 active 减回去，避免主循环永久等待。
struct ActiveGuard(Arc<AtomicUsize>);

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// 桥主循环。阻塞直到 stdin EOF 或收到 done/quit。
///
/// 用 `Builder::new_current_thread` 而不是 `#[tokio::main]`：桥是单进程独立运行，
/// 不需要多线程调度器，少一层启动开销。
pub fn run() {
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("[bridge] 运行时初始化失败: {e}");
            std::process::exit(1);
        }
    };
    rt.block_on(serve());
}

async fn serve() {
    let (cfg, failed) = config::load();
    if !failed.is_empty() {
        eprintln!("[bridge] 以下密钥解不开，相关后端不可用: {failed:?}");
    }

    let sink = Arc::new(Sink::new());
    let received = Arc::new(AtomicUsize::new(0));
    let translated = Arc::new(AtomicUsize::new(0));
    let failed_count = Arc::new(AtomicUsize::new(0));
    // 已提交未结束的段数，退出时用它等所有在飞的请求收尾
    let active = Arc::new(AtomicUsize::new(0));

    let mut session: Option<Arc<Session>> = None;
    // 见过的 index：重复提交会静默覆盖结果，属于数据损坏，必须拒绝
    let mut seen: HashSet<String> = HashSet::new();

    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(64);
    std::thread::spawn(move || stdin_reader(tx));

    // 读到 EOF（外部程序退出/关管道）就跳出，不靠信号或超时，保证不留孤儿进程
    while let Some(line) = rx.recv().await {
        if line.trim().is_empty() {
            continue;
        }

        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                sink.send(json!({ "ok": false, "error": format!("非法 JSON: {e}") }));
                continue;
            }
        };
        let id = req.get("id").cloned().unwrap_or(Value::Null);

        match req.get("op").and_then(|v| v.as_str()).unwrap_or("") {
            "ping" => sink.send(json!({ "id": id, "ok": true, "pong": true, "protocol": 1 })),

            "backends" => sink.send(json!({
                "id": id,
                "ok": true,
                "backends": list_backends(&cfg),
            })),

            "hello" => match start_session(&cfg, &req) {
                Ok(s) => {
                    let resp = json!({
                        "id": id,
                        "ok": true,
                        "protocol": 1,
                        "backend": s.target.label,
                        "from": s.from,
                        "to": s.to,
                        "parallel": s.sem.available_permits(),
                        "quota_api": s.quota_api,
                        "timeout": s.timeout.as_secs(),
                    });
                    session = Some(Arc::new(s));
                    sink.send(resp);
                }
                Err(e) => sink.send(json!({ "id": id, "ok": false, "error": e })),
            },

            "translate" => {
                let Some(s) = &session else {
                    sink.send(json!({ "id": id, "ok": false, "error": "还没握手，先发 hello" }));
                    continue;
                };

                // index 必填：缺了或重复都会让结果静默错位/覆盖
                let index = match req.get("index") {
                    Some(v) if !v.is_null() => v.clone(),
                    _ => {
                        sink.send(json!({
                            "id": id, "ok": false, "error": "缺少 index（外部程序用它归位译文）"
                        }));
                        continue;
                    }
                };
                let key = index.to_string();
                if !seen.insert(key.clone()) {
                    sink.send(json!({
                        "id": id, "index": index, "ok": false,
                        "error": format!("index {key} 重复提交，会覆盖已有译文")
                    }));
                    continue;
                }

                let text = req
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                received.fetch_add(1, Ordering::Relaxed);

                // 空段落不必花一次 API：直接回空串，保持索引对齐
                if text.trim().is_empty() {
                    translated.fetch_add(1, Ordering::Relaxed);
                    sink.send(json!({ "id": id, "index": index, "ok": true, "text": "" }));
                    continue;
                }

                let ctx = req
                    .get("ctx")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                // 背压：在飞的段数到上限时，这里会 await 住，
                // 于是不再读 stdin，管道填满，外部程序自然被限速
                let Ok(inflight) = s.inflight.clone().acquire_owned().await else {
                    break;
                };

                active.fetch_add(1, Ordering::Relaxed);
                tokio::spawn(run_one(
                    s.clone(),
                    sink.clone(),
                    translated.clone(),
                    failed_count.clone(),
                    active.clone(),
                    inflight,
                    id,
                    index,
                    text,
                    ctx,
                ));
            }

            "done" | "quit" => break,

            other => sink.send(json!({
                "id": id,
                "ok": false,
                "error": format!("未知 op: {other}"),
            })),
        }
    }

    // 等所有在飞的翻译收尾，避免外部程序拿到 done 却漏了后面的回包。
    // 任务句柄不累积（用计数而不是 Vec<JoinHandle>），10 万段也不会吃内存。
    let mut waited = 0u64;
    while active.load(Ordering::Relaxed) > 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
        waited += 20;
        if waited > 600_000 {
            eprintln!("[bridge] 等待在飞请求超时，强制退出");
            break;
        }
    }

    sink.send(json!({
        "ok": true,
        "received": received.load(Ordering::Relaxed),
        "translated": translated.load(Ordering::Relaxed),
        "failed": failed_count.load(Ordering::Relaxed),
    }));
}

/// 解析后端 + 归一语言 + 拼提示词，只在握手时做一次
pub(crate) fn start_session(cfg: &AppConfig, req: &Value) -> Result<Session, String> {
    let backend = req.get("backend").and_then(|v| v.as_str()).unwrap_or("");
    if backend.trim().is_empty() {
        return Err("缺少 backend".into());
    }
    let target = providers::resolve(cfg, backend)?;
    let from = lang::normalize(req.get("from").and_then(|v| v.as_str()).unwrap_or(""));
    let to = lang::normalize(req.get("to").and_then(|v| v.as_str()).unwrap_or(""));

    let extra = req.get("system").and_then(|v| v.as_str()).unwrap_or("");
    let system = prompt::system_for(&from, &to, extra);

    // 并行数按官方 QPS 钳制：百度 10，其余专用 API 1，LLM 按外部传的值
    let quota_api = target.kind.is_quota_api();
    let wanted = req.get("parallel").and_then(|v| v.as_u64()).unwrap_or(3).max(1) as usize;
    let parallel = wanted.min(target.kind.max_parallel());

    let timeout = Duration::from_secs(
        req.get("timeout")
            .and_then(|v| v.as_u64())
            .unwrap_or(180)
            .max(10),
    );

    // 在飞上限默认取并发的 4 倍，至少 8：既给流水线留余量，又不至于无限堆积
    let pending = req
        .get("pending")
        .and_then(|v| v.as_u64())
        .map(|v| v.max(1) as usize)
        .unwrap_or_else(|| (parallel * 4).max(8));

    Ok(Session {
        target,
        from,
        to,
        system,
        max_tokens: req.get("max_tokens").and_then(|v| v.as_u64()).unwrap_or(4096) as u32,
        retry: req.get("retry").and_then(|v| v.as_u64()).unwrap_or(2) as u32,
        timeout,
        sem: Arc::new(Semaphore::new(parallel)),
        inflight: Arc::new(Semaphore::new(pending)),
        quota_api,
        parallel,
    })
}

/// 列出配置里可用的后端及是否填好凭据，供外部程序开工前自检
pub(crate) fn list_backends(cfg: &AppConfig) -> Vec<Value> {
    let mut out = Vec::new();
    // resolve 成功时能拿到中文 label；失败时退回 id，方便外部程序照样能显示
    let entry = |id: &str, fallback: String| {
        let resolved = providers::resolve(cfg, id);
        let ready = resolved.is_ok();
        let label = resolved.map(|t| t.label).unwrap_or(fallback);
        json!({ "id": id, "label": label, "ready": ready })
    };

    for id in ["baidu", "tencent", "alicloud", "caiyun"] {
        out.push(entry(id, id.to_string()));
    }
    for p in &cfg.custom_platforms {
        let id = format!("custom:{}", p.name);
        out.push(entry(&id, format!("OpenAI·{}", p.name)));
    }
    out
}

/// 单段翻译核心：等并发许可 → 调后端（带总超时）→ 失败线性退避重试。
/// 桥模式与 MCP 模式共用，保证两种接入方式行为一致。
pub(crate) async fn translate_segment(
    s: &Session,
    text: &str,
    ctx: &str,
) -> Result<String, String> {
    let system = with_ctx(&s.system, ctx);
    let mut last = String::new();

    for attempt in 0..=s.retry {
        // 先拿并发许可，再发请求；许可在本次尝试结束后立刻归还
        let _permit = match s.sem.acquire().await {
            Ok(p) => p,
            Err(_) => {
                last = "并发闸门已关闭".into();
                break;
            }
        };

        let call = providers::translate_one(
            &s.target,
            TranslateOne {
                text,
                from: &s.from,
                to: &s.to,
                system: &system,
                max_tokens: s.max_tokens,
            },
        );

        // 总超时兜底：net.rs 只有连接超时，响应卡住会无限等
        match tokio::time::timeout(s.timeout, call).await {
            Ok(Ok(v)) => return Ok(v),
            Ok(Err(e)) => last = e,
            Err(_) => last = format!("请求超时（{} 秒）", s.timeout.as_secs()),
        }

        if attempt < s.retry {
            // 与批量流水线同一退避形状（jobs/batch.rs）
            tokio::time::sleep(Duration::from_millis(500 * (attempt as u64 + 1))).await;
        }
    }

    Err(last)
}

/// 桥模式的单段任务：计数 + 回包，翻译交给 translate_segment
#[allow(clippy::too_many_arguments)]
async fn run_one(
    s: Arc<Session>,
    sink: Arc<Sink>,
    translated: Arc<AtomicUsize>,
    failed: Arc<AtomicUsize>,
    active: Arc<AtomicUsize>,
    inflight: tokio::sync::OwnedSemaphorePermit,
    id: Value,
    index: Value,
    text: String,
    ctx: String,
) {
    let _inflight = inflight;
    let _active = ActiveGuard(active);
    match translate_segment(&s, &text, &ctx).await {
        Ok(v) => {
            translated.fetch_add(1, Ordering::Relaxed);
            sink.send(json!({ "id": id, "index": index, "ok": true, "text": v }));
        }
        Err(last) => {
            failed.fetch_add(1, Ordering::Relaxed);
            sink.send(json!({ "id": id, "index": index, "ok": false, "error": last }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_is_embedded() {
        // include_str! 是编译期嵌入：打包后的 exe 也能展示协议说明
        assert!(BRIDGE_DOC.contains("翻译桥协议"));
        assert!(BRIDGE_DOC.contains("\"op\":\"hello\""));
    }

    #[test]
    fn ctx_goes_into_system_prompt() {
        let base = "你是翻译。";
        assert_eq!(with_ctx(base, "  "), base);
        let s = with_ctx(base, "上一段原文");
        assert!(s.starts_with(base));
        assert!(s.contains("上一段原文"));
        assert!(s.contains("不要翻译它"));
    }
}
