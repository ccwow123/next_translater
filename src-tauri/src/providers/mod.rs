//! 翻译后端注册表。新增一家后端 = 加一个文件 + 一个枚举变体 + 一个 match 分支。
//! 所有后端共用同一个 `translate_one` 入口，入参统一为 `TranslateOne`。

pub mod aliyun;
pub mod baidu;
pub mod caiyun;
pub mod openai;
pub mod sign;
pub mod tencent;

use crate::store::schema::AppConfig;
use crate::text::lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendKind {
    Baidu,
    Tencent,
    Aliyun,
    Caiyun,
    OpenAiCompat,
}

impl BackendKind {
    /// 专用翻译 API 按调用计费且有 QPS 限制，批量时强制并行 1
    pub fn is_quota_api(self) -> bool {
        !matches!(self, BackendKind::OpenAiCompat)
    }
}

#[derive(Debug, Clone)]
pub enum Cred {
    Baidu {
        appid: String,
        secret: String,
        mode: String,
    },
    Tencent {
        secret_id: String,
        secret_key: String,
        region: String,
    },
    Aliyun {
        access_key_id: String,
        access_key_secret: String,
    },
    Caiyun {
        token: String,
    },
    OpenAi {
        api_key: String,
        base_url: String,
        model: String,
    },
}

#[derive(Debug, Clone)]
pub struct Target {
    pub kind: BackendKind,
    /// 日志与报错里显示的名字
    pub label: String,
    pub cred: Cred,
}

/// 统一的单段翻译入参
pub struct TranslateOne<'a> {
    pub text: &'a str,
    /// 显示名（中文）或 auto
    pub from: &'a str,
    pub to: &'a str,
    pub system: &'a str,
    pub max_tokens: u32,
}

/// 把后端 id 解析成具体的调用目标
pub fn resolve(cfg: &AppConfig, backend: &str) -> Result<Target, String> {
    let p = &cfg.providers;
    let t = match backend {
        "baidu" => {
            if p.baidu.appid.trim().is_empty() || p.baidu.secret.trim().is_empty() {
                return Err("百度翻译缺少 APPID 或密钥".into());
            }
            Target {
                kind: BackendKind::Baidu,
                label: "百度翻译".into(),
                cred: Cred::Baidu {
                    appid: p.baidu.appid.trim().to_string(),
                    secret: p.baidu.secret.trim().to_string(),
                    mode: p.baidu.mode.clone(),
                },
            }
        }
        "tencent" => {
            if p.tencent.secret_id.trim().is_empty() || p.tencent.secret_key.trim().is_empty() {
                return Err("腾讯云机器翻译缺少 SecretId 或 SecretKey".into());
            }
            Target {
                kind: BackendKind::Tencent,
                label: "腾讯云机器翻译".into(),
                cred: Cred::Tencent {
                    secret_id: p.tencent.secret_id.trim().to_string(),
                    secret_key: p.tencent.secret_key.trim().to_string(),
                    region: if p.tencent.region.trim().is_empty() {
                        "ap-guangzhou".into()
                    } else {
                        p.tencent.region.trim().to_string()
                    },
                },
            }
        }
        "alicloud" => {
            if p.alicloud.access_key_id.trim().is_empty()
                || p.alicloud.access_key_secret.trim().is_empty()
            {
                return Err("阿里云机器翻译缺少 AccessKey".into());
            }
            Target {
                kind: BackendKind::Aliyun,
                label: "阿里云机器翻译".into(),
                cred: Cred::Aliyun {
                    access_key_id: p.alicloud.access_key_id.trim().to_string(),
                    access_key_secret: p.alicloud.access_key_secret.trim().to_string(),
                },
            }
        }
        "caiyun" => {
            if p.caiyun.token.trim().is_empty() {
                return Err("彩云小译缺少 Token".into());
            }
            Target {
                kind: BackendKind::Caiyun,
                label: "彩云小译".into(),
                cred: Cred::Caiyun {
                    token: p.caiyun.token.trim().to_string(),
                },
            }
        }
        "siliconflow" => {
            if p.siliconflow.model.trim().is_empty() {
                return Err("硅基流动还没有选择模型".into());
            }
            Target {
                kind: BackendKind::OpenAiCompat,
                label: "硅基流动".into(),
                cred: Cred::OpenAi {
                    api_key: p.siliconflow.api_key.trim().to_string(),
                    base_url: p.siliconflow.base_url.trim().to_string(),
                    model: p.siliconflow.model.trim().to_string(),
                },
            }
        }
        "lmstudio" => {
            if p.lmstudio.model.trim().is_empty() {
                return Err("LM Studio 还没有选择模型".into());
            }
            Target {
                kind: BackendKind::OpenAiCompat,
                label: "LM Studio 本地".into(),
                cred: Cred::OpenAi {
                    api_key: "lm-studio".into(),
                    base_url: p.lmstudio.base_url.trim().to_string(),
                    model: p.lmstudio.model.trim().to_string(),
                },
            }
        }
        other if other.starts_with("custom:") => {
            let name = &other[7..];
            let plat = cfg
                .custom_platforms
                .iter()
                .find(|p| p.name == name)
                .ok_or_else(|| format!("找不到自定义平台「{name}」"))?;
            if plat.model.trim().is_empty() {
                return Err(format!("自定义平台「{name}」还没有填模型"));
            }
            Target {
                kind: BackendKind::OpenAiCompat,
                label: format!("自定义·{name}"),
                cred: Cred::OpenAi {
                    api_key: plat.api_key.trim().to_string(),
                    base_url: plat.base_url.trim().to_string(),
                    model: plat.model.trim().to_string(),
                },
            }
        }
        other => return Err(format!("未知后端：{other}")),
    };
    Ok(t)
}

/// 单段翻译（含各家分段上限处理）。空文本直接返回空串。
pub async fn translate_one(t: &Target, req: TranslateOne<'_>) -> Result<String, String> {
    if req.text.trim().is_empty() {
        return Ok(String::new());
    }
    match t.kind {
        BackendKind::Baidu => baidu::translate(t, req, lang::baidu_code).await,
        BackendKind::Tencent => tencent::translate(t, req, lang::api_code).await,
        BackendKind::Aliyun => aliyun::translate(t, req, lang::api_code).await,
        BackendKind::Caiyun => caiyun::translate(t, req, lang::api_code).await,
        BackendKind::OpenAiCompat => openai::translate(t, req).await,
    }
}

/// 按字符数切段（不是字节数，中文不会被截断）
pub fn split_chunks(text: &str, max_chars: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        return vec![text.to_string()];
    }
    chars
        .chunks(max_chars)
        .map(|c| c.iter().collect())
        .collect()
}

/// 简单的随机盐（百度签名用），避免为它引入 rand
pub fn random_salt() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    nanos % 32769 + 32768
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_by_chars_not_bytes() {
        let text = "中文测试".repeat(3);
        let parts = split_chunks(&text, 4);
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.chars().count() == 4));
        assert_eq!(parts.concat(), text);
    }

    #[test]
    fn quota_apis_are_serialized() {
        assert!(BackendKind::Baidu.is_quota_api());
        assert!(!BackendKind::OpenAiCompat.is_quota_api());
    }

    #[test]
    fn resolve_reports_missing_credentials() {
        let cfg = AppConfig::default();
        assert!(resolve(&cfg, "baidu").is_err());
        assert!(resolve(&cfg, "unknown").is_err());
    }
}
