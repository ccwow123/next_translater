//! 腾讯云机器翻译 TMT：TC3-HMAC-SHA256 签名，按地域调用。

use super::{sign, split_chunks, Cred, Target, TranslateOne};
use crate::net;
use chrono::Utc;
use serde::Serialize;
use serde_json::Value;

const HOST: &str = "https://tmt.tencentcloudapi.com";
const ACTION: &str = "TextTranslate";
const VERSION: &str = "2018-03-21";
const MAX_CHARS: usize = 5000;

#[derive(Serialize)]
struct Payload<'a> {
    #[serde(rename = "SourceText")]
    source_text: &'a str,
    #[serde(rename = "Source")]
    source: &'a str,
    #[serde(rename = "Target")]
    target: &'a str,
    #[serde(rename = "ProjectId")]
    project_id: u32,
}

pub async fn translate(
    t: &Target,
    req: TranslateOne<'_>,
    code: fn(&str) -> &'static str,
) -> Result<String, String> {
    let (secret_id, secret_key, region) = match &t.cred {
        Cred::Tencent {
            secret_id,
            secret_key,
            region,
        } => (secret_id, secret_key, region),
        _ => return Err("后端类型不匹配：期望腾讯云".into()),
    };

    let from = code(req.from);
    let to = code(req.to);

    let mut out = String::new();
    for chunk in split_chunks(req.text, MAX_CHARS) {
        out.push_str(&one_chunk(secret_id, secret_key, region, &chunk, from, to).await?);
    }
    Ok(out)
}

async fn one_chunk(
    secret_id: &str,
    secret_key: &str,
    region: &str,
    text: &str,
    from: &str,
    to: &str,
) -> Result<String, String> {
    let body = serde_json::to_vec(&Payload {
        source_text: text,
        source: from,
        target: to,
        project_id: 0,
    })
    .map_err(|e| e.to_string())?;

    let now = Utc::now();
    let date = now.format("%Y-%m-%d").to_string();
    let timestamp = now.timestamp().to_string();
    let auth = sign::tc3_authorization(secret_id, secret_key, &timestamp, &date, &body);

    let resp = net::client()
        .post(HOST)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("X-TC-Action", ACTION)
        .header("X-TC-Version", VERSION)
        .header("X-TC-Region", region)
        .header("X-TC-Timestamp", &timestamp)
        .header("X-TC-SignedHeaders", "content-type;host;x-tc-action")
        .header("Authorization", &auth)
        .body(body)
        .send()
        .await
        .map_err(|e| format!("网络错误: {e}"))?;

    let status = resp.status().as_u16();
    let text_body = resp.text().await.map_err(|e| format!("读取响应失败: {e}"))?;
    if status != 200 {
        return Err(net::describe(status, &text_body));
    }

    let data: Value =
        serde_json::from_str(&text_body).map_err(|e| format!("响应非 JSON: {e} ({text_body:.300})"))?;
    let response = data.get("Response").cloned().unwrap_or(Value::Null);

    if let Some(err) = response.get("Error") {
        let code = err.get("Code").and_then(|v| v.as_str()).unwrap_or("未知错误");
        let msg = err.get("Message").and_then(|v| v.as_str()).unwrap_or_default();
        return Err(format!("{code}: {msg}"));
    }

    response
        .get("TargetText")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("无法识别的响应: {text_body:.300}"))
}
