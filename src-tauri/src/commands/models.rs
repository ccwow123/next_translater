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

fn openai_creds(cfg: &AppConfig, backend: &str) -> Result<(String, String), String> {
    let target = resolve(cfg, backend)?;
    match target.cred {
        Cred::OpenAi {
            api_key, base_url, ..
        } => Ok((base_url, api_key)),
        _ => Err("该后端不是 OpenAI 兼容接口".into()),
    }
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
