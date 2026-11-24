//! MCP（Model Context Protocol）接入：让 AI 助手直接调用翻译能力。
//!
//! 入口：`next-translater.exe --mcp`。与 `--bridge` 并列，都在 Tauri 初始化前拦下。
//!
//! 传输：stdio，JSON-RPC 2.0，一行一条 JSON。只实现 tools 能力：
//! - initialize（回显客户端协议版本）/ notifications/initialized（忽略）
//! - ping / tools/list / tools/call
//!
//! stdout 只允许协议消息，所有日志走 stderr（项目教训 L002）。
//! 翻译内核复用 bridge::translate_segment，两种模式行为一致。

use crate::bridge::{
    list_backends, start_session, stdin_reader, translate_segment, Session, Sink,
};
use crate::store::{config, schema::AppConfig};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 命令行开关。命中即走 MCP 模式，不初始化 Tauri。
pub const MCP_FLAG: &str = "--mcp";

/// 客户端没带版本时用的兜底值（本机 mcp 2.x 报 2025-11-25）
const DEFAULT_PROTOCOL: &str = "2025-11-25";
const SERVER_NAME: &str = "next-translater";

/// 与 bridge 一样用单线程 runtime：本模式只有一个进程、无 CPU 密集调度需求
pub fn run() {
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("[mcp] 运行时初始化失败: {e}");
            std::process::exit(1);
        }
    };
    rt.block_on(serve());
}

fn ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn rpc_error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message.into() }
    })
}

/// 工具结果统一包装成「文本内容 + isError」，失败时 AI 也能看到错误文本
fn tool_result(text: String, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error
    })
}

fn pretty(value: Value) -> String {
    serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string())
}

/// 工具清单：描述里强调「格式标记要留在段内」，避免 AI 拆坏结构化文件
fn tool_defs() -> Value {
    json!([
        {
            "name": "list_available_backends",
            "description": "List configured translation backends and whether credentials are present (ready=true). Also returns the current backend, languages and real parallelism. Call this before translating if unsure which backend to use.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "translate",
            "description": "Translate one text segment. Keep inline format markers (Markdown hashes, HTML/XML tags, placeholders) inside the text; do NOT split a structured file into pieces that lose its markers. Empty text returns empty string without calling the API.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": { "type": "string", "description": "The text segment to translate" },
                    "ctx": { "type": "string", "description": "Optional surrounding original text, used only to understand references; it is NOT translated" }
                },
                "required": ["text"]
            }
        },
        {
            "name": "translate_batch",
            "description": "Translate many segments in one batch, preserving input order. Uses the same parallel pipeline as the app. Keep format markers inside each segment. Failed segments keep their original text and appear in errors.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "texts": { "type": "array", "items": { "type": "string" }, "description": "Segments to translate, in order. Paragraph-level granularity is recommended." },
                    "ctxs": { "type": "array", "items": { "type": "string" }, "description": "Optional previous-segment original text for each index; same length as texts" }
                },
                "required": ["texts"]
            }
        },
        {
            "name": "reconfigure",
            "description": "Switch backend or languages mid-session. Closes the current session and re-handshakes. Pass only the fields you want to change; omitted fields keep the app's saved values.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "backend": { "type": "string", "description": "Backend id, e.g. baidu / tencent / custom:某平台. Use list_available_backends to discover valid ids." },
                    "from": { "type": "string", "description": "Source language display name, e.g. 英文 / 日文 / 自动检测" },
                    "to": { "type": "string", "description": "Target language display name, e.g. 中文 / 英文" },
                    "parallel": { "type": "integer", "description": "Parallel requests; clamped to the backend QPS limit" },
                    "system": { "type": "string", "description": "Extra instruction appended after the built-in prompt" }
                }
            }
        }
    ])
}

/// 从 AppConfig 生成会话参数；overrides 只覆盖显式传入的字段
fn session_req(cfg: &AppConfig, overrides: &Value) -> Value {
    let s = |k: &str| overrides.get(k).and_then(|v| v.as_str()).map(str::to_string);
    let n = |k: &str| overrides.get(k).and_then(|v| v.as_u64());
    json!({
        "backend": s("backend").unwrap_or_else(|| cfg.backend.clone()),
        "from": s("from").unwrap_or_else(|| cfg.from.clone()),
        "to": s("to").unwrap_or_else(|| cfg.to.clone()),
        "parallel": n("parallel").unwrap_or(cfg.parallel as u64),
        "retry": n("retry").unwrap_or(cfg.retry as u64),
        "max_tokens": n("max_tokens").unwrap_or(cfg.max_tokens as u64),
        "system": s("system").unwrap_or_else(|| cfg.system.clone()),
    })
}

fn session_info(s: &Session) -> Value {
    json!({
        "backend": s.target.label,
        "from": s.from,
        "to": s.to,
        "parallel": s.parallel,
        "quota_api": s.quota_api,
        "retry": s.retry,
        "max_tokens": s.max_tokens,
        "timeout": s.timeout.as_secs(),
    })
}

/// 首次调用才建会话；reconfigure 传 overrides 时强制重建。
fn ensure_session(
    cfg: &AppConfig,
    session: &mut Option<Arc<Session>>,
    overrides: Option<&Value>,
) -> Result<Arc<Session>, String> {
    if overrides.is_none() {
        if let Some(s) = &*session {
            return Ok(s.clone());
        }
    }
    let req = session_req(cfg, overrides.unwrap_or(&Value::Null));
    let built = Arc::new(start_session(cfg, &req)?);
    eprintln!(
        "[mcp] session: {} {}->{}, parallel={}",
        built.target.label, built.from, built.to, built.parallel
    );
    *session = Some(built.clone());
    Ok(built)
}

/// 批量翻译：用 inflight 信号量做背压，按 index 归位。
async fn batch_translate(
    s: Arc<Session>,
    texts: Vec<String>,
    ctxs: Vec<String>,
) -> (Vec<String>, BTreeMap<usize, String>) {
    let mut results: Vec<Option<String>> = vec![None; texts.len()];
    let mut errors = BTreeMap::new();
    let mut set = tokio::task::JoinSet::new();

    for i in 0..texts.len() {
        // channel 满了就在 await 处让出，让已提交任务完成并归还 permit
        let Ok(permit) = s.inflight.clone().acquire_owned().await else {
            errors.insert(i, "并发闸门已关闭".into());
            continue;
        };
        let s2 = s.clone();
        let text = texts[i].clone();
        let ctx = ctxs[i].clone();
        set.spawn(async move {
            let _permit = permit;
            if text.trim().is_empty() {
                (i, Ok(String::new()))
            } else {
                (i, translate_segment(&s2, &text, &ctx).await)
            }
        });
    }

    while let Some(joined) = set.join_next().await {
        match joined {
            Ok((i, Ok(v))) => results[i] = Some(v),
            Ok((i, Err(e))) => {
                errors.insert(i, e);
                results[i] = Some(texts[i].clone()); // 失败保留原文
            }
            Err(e) => eprintln!("[mcp] 翻译任务异常: {e}"),
        }
    }

    let out = results
        .into_iter()
        .enumerate()
        .map(|(i, v)| v.unwrap_or_else(|| texts[i].clone()))
        .collect();
    (out, errors)
}

async fn handle_call(
    id: Value,
    params: &Value,
    cfg: &AppConfig,
    session: &mut Option<Arc<Session>>,
) -> Value {
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    eprintln!("[mcp] tools/call {name}");

    let (text, is_error) = match name {
        "list_available_backends" => {
            let mut info = json!({ "backends": list_backends(cfg) });
            if let Some(s) = &*session {
                info["current"] = session_info(s);
            } else {
                info["current"] = json!({
                    "backend": cfg.backend,
                    "from": cfg.from,
                    "to": cfg.to,
                    "parallel": cfg.parallel,
                    "note": "会话尚未建立，首次翻译时按以上配置创建"
                });
            }
            (pretty(info), false)
        }

        "translate" => {
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let ctx = args.get("ctx").and_then(|v| v.as_str()).unwrap_or("");
            if text.trim().is_empty() {
                (String::new(), false)
            } else {
                match ensure_session(cfg, session, None) {
                    Ok(s) => match translate_segment(&s, text, ctx).await {
                        Ok(v) => (v, false),
                        Err(e) => (format!("翻译失败: {e}"), true),
                    },
                    Err(e) => (format!("无法创建翻译会话: {e}"), true),
                }
            }
        }

        "translate_batch" => {
            let Some(arr) = args.get("texts").and_then(|v| v.as_array()) else {
                return ok(
                    id,
                    tool_result("缺少 texts（字符串数组）".into(), true),
                );
            };
            let texts: Vec<String> = arr
                .iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect();
            let ctxs: Vec<String> = match args.get("ctxs").and_then(|v| v.as_array()) {
                Some(a) => a
                    .iter()
                    .map(|v| v.as_str().unwrap_or("").to_string())
                    .collect(),
                None => vec![String::new(); texts.len()],
            };
            if ctxs.len() != texts.len() {
                return ok(
                    id,
                    tool_result("ctxs 长度必须与 texts 一致".into(), true),
                );
            }
            match ensure_session(cfg, session, None) {
                Ok(s) => {
                    let (out, errors) = batch_translate(s, texts, ctxs).await;
                    let err_obj: serde_json::Map<String, Value> = errors
                        .into_iter()
                        .map(|(i, e)| (i.to_string(), Value::String(e)))
                        .collect();
                    (pretty(json!({ "translated": out, "errors": err_obj })), false)
                }
                Err(e) => (format!("无法创建翻译会话: {e}"), true),
            }
        }

        "reconfigure" => {
            let overrides = json!({
                "backend": args.get("backend").and_then(|v| v.as_str()),
                "from": args.get("from").and_then(|v| v.as_str()),
                "to": args.get("to").and_then(|v| v.as_str()),
                "parallel": args.get("parallel").and_then(|v| v.as_u64()),
                "system": args.get("system").and_then(|v| v.as_str()),
            });
            match ensure_session(cfg, session, Some(&overrides)) {
                Ok(s) => (pretty(session_info(&s)), false),
                Err(e) => (format!("切换失败: {e}"), true),
            }
        }

        other => return rpc_error(id, -32602, format!("未知工具: {other}")),
    };

    ok(id, tool_result(text, is_error))
}

async fn serve() {
    let (cfg, failed) = config::load();
    if !failed.is_empty() {
        eprintln!("[mcp] 以下密钥解不开，相关后端不可用: {failed:?}");
    }

    let sink = Arc::new(Sink::new());
    let mut session: Option<Arc<Session>> = None;
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(64);
    std::thread::spawn(move || stdin_reader(tx));

    eprintln!("[mcp] MCP server ready (stdio)");

    while let Some(line) = rx.recv().await {
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                sink.send(rpc_error(Value::Null, -32700, format!("非法 JSON: {e}")));
                continue;
            }
        };

        // 无 id = 通知（如 notifications/initialized），不响应
        let Some(id) = req.get("id").cloned() else {
            continue;
        };
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or(json!({}));

        let resp = match method {
            "initialize" => {
                let version = params
                    .get("protocolVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or(DEFAULT_PROTOCOL);
                ok(
                    id,
                    json!({
                        "protocolVersion": version,
                        "capabilities": { "tools": {} },
                        "serverInfo": {
                            "name": SERVER_NAME,
                            "version": env!("CARGO_PKG_VERSION")
                        },
                        "instructions": "Local translation service. Call list_available_backends to check credentials, then translate or translate_batch. Keep format markers inside each text segment."
                    }),
                )
            }
            "ping" => ok(id, json!({})),
            "tools/list" => ok(id, json!({ "tools": tool_defs() })),
            "tools/call" => handle_call(id, &params, &cfg, &mut session).await,
            other => rpc_error(id, -32601, format!("Method not found: {other}")),
        };
        sink.send(resp);
    }

    eprintln!("[mcp] stdin EOF，退出");
}
