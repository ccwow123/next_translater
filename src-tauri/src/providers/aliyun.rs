//! 阿里云机器翻译 alimt：RPC 签名（HMAC-SHA1）+ 特殊百分号编码。

use super::{sign, split_chunks, Cred, Target, TranslateOne};
use crate::net;
use chrono::Utc;
use serde_json::Value;

const ENDPOINT: &str = "https://mt.aliyuncs.com";
const ACTION: &str = "TranslateGeneral";
const VERSION: &str = "2018-10-12";
const MAX_CHARS: usize = 3000;

pub async fn translate(
    t: &Target,
    req: TranslateOne<'_>,
    code: fn(&str) -> &'static str,
) -> Result<String, String> {
    let (id, secret) = match &t.cred {
        Cred::Aliyun {
            access_key_id,
            access_key_secret,
        } => (access_key_id, access_key_secret),
        _ => return Err("后端类型不匹配：期望阿里云".into()),
    };

    let from = code(req.from);
    let to = code(req.to);

    let mut out = String::new();
    for chunk in split_chunks(req.text, MAX_CHARS) {
        out.push_str(&one_chunk(id, secret, &chunk, from, to).await?);
    }
    Ok(out)
}

async fn one_chunk(
    access_key_id: &str,
    access_key_secret: &str,
    text: &str,
    from: &str,
    to: &str,
) -> Result<String, String> {
    let mut params: Vec<(String, String)> = vec![
        ("Action".into(), ACTION.into()),
        ("AccessKeyId".into(), access_key_id.into()),
        ("Format".into(), "JSON".into()),
        ("SignatureMethod".into(), "HMAC-SHA1".into()),
        ("SignatureNonce".into(), uuid::Uuid::new_v4().to_string()),
        ("SignatureVersion".into(), "1.0".into()),
        (
            "Timestamp".into(),
            Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        ),
        ("Version".into(), VERSION.into()),
        ("FormatType".into(), "text".into()),
        ("Scene".into(), "general".into()),
        ("SourceLanguage".into(), from.into()),
        ("TargetLanguage".into(), to.into()),
        ("SourceText".into(), text.into()),
    ];

    let (_canon, _sts, signature) = sign::aliyun_sign(access_key_secret, &params);
    params.push(("Signature".into(), signature));

    let body = params
        .iter()
        .map(|(k, v)| format!("{}={}", sign::pct_encode(k), sign::pct_encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let resp = net::client()
        .post(ENDPOINT)
        .header("Content-Type", "application/x-www-form-urlencoded")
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

    if let Some(code) = data.get("Code") {
        let ok = match code {
            Value::String(s) => s == "200",
            Value::Number(n) => n.as_i64() == Some(200),
            _ => true,
        };
        if !ok {
            let msg = data.get("Message").and_then(|v| v.as_str()).unwrap_or_default();
            return Err(format!("Code={code} Message={msg}"));
        }
    }

    if let Some(t) = data.get("Translated").and_then(|v| v.as_str()) {
        return Ok(t.to_string());
    }
    if let Some(t) = data
        .get("Data")
        .and_then(|d| d.get("Translated"))
        .and_then(|v| v.as_str())
    {
        return Ok(t.to_string());
    }

    Err(format!("无法识别的响应: {text_body:.300}"))
}
