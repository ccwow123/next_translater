use crate::providers::{openai, resolve, BackendKind, Cred, TranslateOne};
use crate::state::AppState;
use crate::store::schema::AppConfig;
use serde::Serialize;
use std::time::Instant;
use tauri::State;

#[derive(Serialize)]
pub struct TestResult {
    pub ok: bool,
    pub message: String,
    pub latency_ms: u128,
}

/// 新增/编辑 OpenAI 平台时的探测结果：能否连通 + 拉到的模型列表
#[derive(Serialize)]
pub struct ProbeResult {
    pub ok: bool,
    pub message: String,
    pub latency_ms: u128,
    pub models: Vec<String>,
}

/// 校验表单里手填的接口地址：必须是 http(s)，并去掉尾部斜杠
fn normalize_base_url(raw: &str) -> Result<String, String> {
    let url = raw.trim().trim_end_matches('/');
    if url.is_empty() {
        return Err("请先填写接口地址".into());
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("接口地址需以 http:// 或 https:// 开头".into());
    }
    Ok(url.to_string())
}

fn openai_creds(cfg: &AppConfig, backend: &str) -> Result<(String, String), String> {
    let target = resolve(cfg, backend)?;
    match target.cred {
        Cred::OpenAi {
            api_key, base_url, ..
        } => Ok((base_url, api_key)),
        _ => Err("该后端不是 OpenAI 兼容接口".into()),
    }
}

/// 目标语言下拉数据：按后端返回支持的中文显示名。
/// 语言目录集中在 `text/lang.rs`，前端不写死语言表，加语言只改 Rust 侧。
#[tauri::command]
pub fn languages_list(backend: String) -> Vec<String> {
    crate::providers::supported_target_langs(&backend)
}

#[tauri::command]
pub async fn models_list(
    state: State<'_, AppState>,
    backend: String,
) -> Result<Vec<String>, String> {
    let cfg = state.config();
    let (base_url, api_key) = openai_creds(&cfg, &backend)?;
    let mut models = openai::list_models(&base_url, &api_key).await?;
    models.sort();
    Ok(models)
}

/// 用表单里尚未保存的地址/密钥探测 OpenAI 兼容接口，一次返回连通性 + 模型列表
#[tauri::command]
pub async fn openai_probe(base_url: String, api_key: String) -> Result<ProbeResult, String> {
    let base = normalize_base_url(&base_url)?;
    let started = Instant::now();
    let outcome = openai::list_models(&base, api_key.trim()).await;
    let latency_ms = started.elapsed().as_millis();

    Ok(match outcome {
        Ok(mut models) => {
            models.sort();
            let count = models.len();
            ProbeResult {
                ok: true,
                message: format!("连接成功，可用模型 {count} 个"),
                latency_ms,
                models,
            }
        }
        Err(e) => ProbeResult {
            ok: false,
            message: e,
            latency_ms,
            models: Vec::new(),
        },
    })
}

/// 测试连接：LLM 类拉模型列表，专用 API 类翻一句 "hello" 探活
#[tauri::command]
pub async fn connection_test(
    state: State<'_, AppState>,
    backend: String,
) -> Result<TestResult, String> {
    let cfg = state.config();
    let target = resolve(&cfg, &backend)?;
    let started = Instant::now();

    let outcome: Result<String, String> = if target.kind == BackendKind::OpenAiCompat {
        let (base_url, api_key) = openai_creds(&cfg, &backend)?;
        openai::list_models(&base_url, &api_key)
            .await
            .map(|m| format!("连接成功，可用模型 {} 个", m.len()))
    } else {
        crate::providers::translate_one(
            &target,
            TranslateOne {
                text: "hello",
                from: "英文",
                to: "中文",
                system: "",
                max_tokens: 64,
            },
        )
        .await
        .map(|_| "连接成功，翻译探活通过".to_string())
    };

    let latency_ms = started.elapsed().as_millis();
    Ok(match outcome {
        Ok(msg) => TestResult {
            ok: true,
            message: msg,
            latency_ms,
        },
        Err(e) => TestResult {
            ok: false,
            message: e,
            latency_ms,
        },
    })
}
