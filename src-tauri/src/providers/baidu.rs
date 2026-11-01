//! 百度翻译：llm 走大模型接口，general 走通用翻译；签名鉴权 md5(appid+q+salt+密钥)。

use super::{random_salt, split_chunks, Cred, Target, TranslateOne};
use crate::net;
use crate::providers::sign::md5_hex;
use serde_json::Value;

const LLM_ENDPOINT: &str = "https://fanyi-api.baidu.com/ait/api/aiTextTranslate";
const GENERAL_ENDPOINT: &str = "https://fanyi-api.baidu.com/api/trans/vip/translate";
const MAX_CHARS: usize = 4500;

pub async fn translate(
    t: &Target,
    req: TranslateOne<'_>,
    code: fn(&str) -> &'static str,
) -> Result<String, String> {
    let (appid, secret, mode) = match &t.cred {
        Cred::Baidu {
            appid,
            secret,
            mode,
        } => (appid, secret, mode),
        _ => return Err("后端类型不匹配：期望百度".into()),
    };

    let is_llm = mode != "general";
    let endpoint = if is_llm { LLM_ENDPOINT } else { GENERAL_ENDPOINT };
    let from = code(req.from);
    let to = code(req.to);

    let mut out = String::new();
    for chunk in split_chunks(req.text, MAX_CHARS) {
        out.push_str(&one_chunk(appid, secret, &chunk, from, to, endpoint, is_llm).await?);
    }
    Ok(out)
}

/// llm 端点用 `Authorization: Bearer <API Key>`；general 端点用 md5 签名。
/// 这条规则来自旧版 `_sync_baidu_auth`：auth = apikey if mode == llm else sign。
async fn one_chunk(
    appid: &str,
    secret: &str,
    text: &str,
    from: &str,
    to: &str,
    endpoint: &str,
    use_api_key: bool,
) -> Result<String, String> {
    let mut form: Vec<(String, String)> = vec![
        ("appid".into(), appid.to_string()),
        ("q".into(), text.to_string()),
        ("from".into(), from.to_string()),
        ("to".into(), to.to_string()),
    ];

    if !use_api_key {
        let salt = random_salt();
        let sign = md5_hex(&format!("{appid}{text}{salt}{secret}"));
        form.push(("salt".into(), salt.to_string()));
        form.push(("sign".into(), sign));
    }

    let mut request = net::client().post(endpoint);
    if use_api_key {
        request = request.header("Authorization", format!("Bearer {secret}"));
    }

    let resp = request
        .form(&form)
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

    if let Some(code) = data.get("error_code") {
        let code_s = match code {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        if !code_s.is_empty() && code_s != "0" {
            let msg = data
                .get("error_msg")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            if code_s == "54001" {
                return Err(format!(
                    "54001: {msg} — 签名校验失败。若账号使用新式 API Key 鉴权，请把密钥换成 API Key；\
                     若用签名鉴权，请核对 APPID 与密钥是否匹配、无多余空格。"
                ));
            }
            return Err(format!("{code_s}: {msg}"));
        }
    }

    if let Some(list) = data.get("trans_result").and_then(|v| v.as_array()) {
        let joined: String = list
            .iter()
            .filter_map(|item| item.get("dst").and_then(|d| d.as_str()))
            .collect();
        return Ok(joined);
    }

    for key in ["data", "result", "translation"] {
        if let Some(s) = data.get(key).and_then(|v| v.as_str()) {
            return Ok(s.to_string());
        }
    }

    Err(format!("无法识别的响应: {body:.300}"))
}
