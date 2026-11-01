//! 彩云小译：X-Authorization: token <token>，主要面向译入中文。

use super::{split_chunks, Cred, Target, TranslateOne};
use crate::net;
use serde_json::{json, Value};

const ENDPOINT: &str = "https://api.interpreter.caiyunai.com/v1/translator";
const MAX_CHARS: usize = 2000;

/// 彩云支持的语言代码（语言列表命令据此过滤；目标为中文时源语言可用 auto）
pub const SUPPORTED_SRC: [&str; 8] = ["zh", "en", "ja", "ko", "fr", "de", "ru", "es"];

/// 目标为中文用 auto 方向，其余尽力构造 a2b
fn pick_trans_type(from: &str, to: &str) -> Option<String> {
    if to == "zh" {
        return Some("auto2zh".to_string());
    }
    if SUPPORTED_SRC.contains(&from) {
        Some(format!("{from}2{to}"))
    } else {
        None
    }
}

pub async fn translate(
    t: &Target,
    req: TranslateOne<'_>,
    code: fn(&str) -> &'static str,
) -> Result<String, String> {
    let token = match &t.cred {
        Cred::Caiyun { token } => token,
        _ => return Err("后端类型不匹配：期望彩云".into()),
    };

    let from = code(req.from);
    let to = code(req.to);

    let trans_type = pick_trans_type(from, to).ok_or_else(|| {
        format!("彩云小译不支持「{from}→{to}」方向；彩云主要支持翻译为中文，建议换其他后端。")
    })?;

    let mut out = String::new();
    for chunk in split_chunks(req.text, MAX_CHARS) {
        out.push_str(&one_chunk(token, &chunk, &trans_type).await?);
    }
    Ok(out)
}

async fn one_chunk(token: &str, text: &str, trans_type: &str) -> Result<String, String> {
    let payload = json!({
        "source": [text],
        "trans_type": trans_type,
        "request_id": format!("tr_{}", &uuid::Uuid::new_v4().simple().to_string()[..16]),
        "detect": trans_type.starts_with("auto"),
        "media": "text",
    });

    let resp = net::client()
        .post(ENDPOINT)
        .header("Content-Type", "application/json")
        .header("X-Authorization", format!("token {token}"))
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

    let rc = data.get("rc").cloned().unwrap_or(Value::Null);
    let has_msg = data
        .get("message")
        .and_then(|v| v.as_str())
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    if has_msg && rc.as_i64() != Some(0) && !rc.is_null() {
        return Err(format!(
            "rc={} {}",
            rc,
            data.get("message").and_then(|v| v.as_str()).unwrap_or_default()
        ));
    }

    match data.get("target") {
        Some(Value::Array(list)) => Ok(list
            .iter()
            .map(|v| v.as_str().unwrap_or_default())
            .collect::<String>()),
        Some(Value::String(s)) => Ok(s.clone()),
        _ => Err(format!("无法识别的响应: {body:.300}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_direction() {
        assert_eq!(pick_trans_type("en", "zh").as_deref(), Some("auto2zh"));
        assert_eq!(pick_trans_type("en", "ja").as_deref(), Some("en2ja"));
        assert_eq!(pick_trans_type("auto", "ko"), None);
    }
}
