//! 配置读写：加载时解密、保存时加密，全部走原子写。

use super::{
    atomic, crypto,
    schema::{AppConfig, CONFIG_VERSION},
};
use crate::paths;
use std::path::Path;

/// 对配置里所有密钥槽位做一次变换（解密或加密），失败槽位会被记录并置空
fn map_secrets(cfg: &mut AppConfig, f: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut failed: Vec<String> = Vec::new();

    {
        let apply = |slot: &mut String, label: &'static str, failed: &mut Vec<String>| {
            if slot.is_empty() {
                return;
            }
            match f(slot) {
                Some(v) => *slot = v,
                None => {
                    failed.push(label.to_string());
                    *slot = String::new();
                }
            }
        };

        apply(
            &mut cfg.providers.baidu.secret,
            "baidu.secret",
            &mut failed,
        );
        apply(
            &mut cfg.providers.siliconflow.api_key,
            "siliconflow.api_key",
            &mut failed,
        );
        apply(
            &mut cfg.providers.tencent.secret_key,
            "tencent.secret_key",
            &mut failed,
        );
        apply(
            &mut cfg.providers.alicloud.access_key_secret,
            "alicloud.access_key_secret",
            &mut failed,
        );
        apply(&mut cfg.providers.caiyun.token, "caiyun.token", &mut failed);
    }

    for (i, p) in cfg.custom_platforms.iter_mut().enumerate() {
        if p.api_key.is_empty() {
            continue;
        }
        match f(&p.api_key) {
            Some(v) => p.api_key = v,
            None => {
                failed.push(format!("custom_platforms[{i}].api_key"));
                p.api_key = String::new();
            }
        }
    }

    failed
}

/// 是否所有非空密钥都已带 DPAPI 前缀（用于拒绝明文落盘）
fn all_sealed(cfg: &AppConfig) -> bool {
    fn ok(s: &str) -> bool {
        s.is_empty() || s.starts_with(crypto::PREFIX)
    }
    ok(&cfg.providers.baidu.secret)
        && ok(&cfg.providers.siliconflow.api_key)
        && ok(&cfg.providers.tencent.secret_key)
        && ok(&cfg.providers.alicloud.access_key_secret)
        && ok(&cfg.providers.caiyun.token)
        && cfg.custom_platforms.iter().all(|p| ok(&p.api_key))
}

/// 从磁盘读配置；不存在或损坏时返回默认值
pub fn load() -> (AppConfig, Vec<String>) {
    let path = paths::config_path();
    if !path.exists() {
        let mut cfg = AppConfig::default();
        cfg.normalize();
        return (cfg, Vec::new());
    }
    match atomic::read_text(&path) {
        Ok(text) => match serde_json::from_str::<AppConfig>(&text) {
            Ok(mut cfg) => {
                let failed = map_secrets(&mut cfg, &|s| crypto::open(s));
                cfg.normalize();
                (cfg, failed)
            }
            Err(e) => {
                eprintln!("[config] 解析失败，使用默认值: {e}");
                (AppConfig::default(), Vec::new())
            }
        },
        Err(e) => {
            eprintln!("[config] 读取失败，使用默认值: {e}");
            (AppConfig::default(), Vec::new())
        }
    }
}

/// 写配置：先加密密钥字段，再原子落盘。加密失败则拒绝保存，绝不写明文。
pub fn save(cfg: &AppConfig) -> Result<(), String> {
    let mut out = cfg.clone();
    out.version = CONFIG_VERSION;
    out.normalize();

    map_secrets(&mut out, &|s| Some(crypto::seal(s).0));

    if !all_sealed(&out) {
        return Err("DPAPI 加密失败，已拒绝以明文保存密钥".into());
    }

    let text = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
    atomic::write_atomic(&paths::config_path(), &text).map_err(|e| e.to_string())
}

/// 供迁移层使用：把任意 JSON 写回指定路径（不做加密变换）
pub fn save_raw(path: &Path, value: &serde_json::Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    atomic::write_atomic(path, &text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_plaintext_secrets() {
        let mut cfg = AppConfig::default();
        cfg.providers.caiyun.token = "裸明文".into();
        assert!(!all_sealed(&cfg));
    }

    #[test]
    fn accepts_empty_and_sealed() {
        let mut cfg = AppConfig::default();
        assert!(all_sealed(&cfg));
        cfg.providers.caiyun.token = format!("{}abc", crypto::PREFIX);
        assert!(all_sealed(&cfg));
    }
}
