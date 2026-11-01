//! OpenAI 兼容后端：硅基流动 / LM Studio / 用户自建 OpenAI 平台共用同一条链路。

use super::{Cred, Target, TranslateOne};
use crate::net;
use crate::text::prompt;
use serde_json::{json, Value};

fn join(base_url: &str, path: &str) -> String {
    format!("{}/{}", base_url.trim_end_matches('/'), path)
}

/// 拉取模型列表（也用作连通性探测）
pub async fn list_models(base_url: &str, api_key: &str) -> Result<Vec<String>, String> {
    let resp = net::client()
        .get(join(base_url, "models"))
        .bearer_auth(api_key)
        .send()
        .await
        .map_err(|e| format!("网络错误: {e}"))?;

    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(|e| format!("读取响应失败: {e}"))?;
    if status != 200 {
        return Err(net::describe(status, &body));
    }

    let data: Value =
        serde_json::from_str(&body).map_err(|e| format!("响应非 JSON: {e} ({body:.300})"))?;
    let models: Vec<String> = data
        .get("data")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m.get("id").and_then(|v| v.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default();

    if models.is_empty() {
        return Err("接口没有返回任何模型".into());
    }
    Ok(models)
}

/// 非流式 chat completion
pub async fn chat(
    base_url: &str,
    api_key: &str,
    model: &str,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> Result<String, String> {
    let payload = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user },
        ],
        "temperature": 0.2,
        "max_tokens": max_tokens,
    });

    let resp = net::client()
        .post(join(base_url, "chat/completions"))
        .bearer_auth(api_key)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("网络错误: {e}"))?;

    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(|e| format!("读取响应失败: {e}"))?;
    if status != 200 {
        return Err(net::describe(status, &body));
    }

    let data: Value =
        serde_json::from_str(&body).map_err(|e| format!("响应非 JSON: {e} ({body:.300})"))?;

    data.get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("解析响应失败: {body:.300}"))
}

pub async fn translate(t: &Target, req: TranslateOne<'_>) -> Result<String, String> {
    let (api_key, base_url, model) = match &t.cred {
        Cred::OpenAi {
            api_key,
            base_url,
            model,
        } => (api_key, base_url, model),
        _ => return Err("后端类型不匹配：期望 OpenAI 兼容".into()),
    };

    let system = if req.system.trim().is_empty() {
        prompt::build_system_prompt(req.from, req.to)
    } else {
        req.system.to_string()
    };

    let raw = chat(
        base_url,
        api_key,
        model,
        &system,
        req.text,
        req.max_tokens.max(256),
    )
    .await?;

    Ok(prompt::strip_fences(&raw))
}
