//! 旧版配置（~/.translate_gui_config.json）导入。
//!
//! 三种历史密钥形态全部兼容：
//! 1. `*_enc` = 裸 DPAPI blob 的 base64（新版 `dpapi:v1:` 前缀也可解）
//! 2. `*_enc` = `PLAIN:` 前缀的明文（旧版 DPAPI 失败时的降级残留）
//! 3. 更早的明文键（`appkey` / `api_key` / `secret_key` / `access_key_secret` / `token`）
//!
//! 全程只读旧文件，绝不写回。

use crate::paths;
use crate::store::crypto;
use crate::text::prompt;
use crate::store::schema::{
    Accent, AppConfig, BaiduConfig, CaiyunConfig, CustomPlatform, SiliconflowConfig, TencentConfig,
    Theme, WindowState,
};
use crate::text::lang;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Clone, Debug)]
pub struct PreviewField {
    pub label: String,
    pub value: String,
    pub sensitive: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct PreviewPlatform {
    pub name: String,
    pub base_url: String,
    pub model: String,
    pub has_key: bool,
    pub key_decryptable: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct LegacyPreview {
    pub path: String,
    pub fields: Vec<PreviewField>,
    pub platforms: Vec<PreviewPlatform>,
    pub undecryptable: Vec<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ImportOptions {
    /// 空数组表示导入所有有内容的后端
    pub backends: Vec<String>,
    pub import_settings: bool,
    pub import_platforms: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImportResult {
    pub config: AppConfig,
    pub imported: usize,
}

pub struct Legacy {
    pub cfg: AppConfig,
    pub undecryptable: Vec<String>,
    /// 旧配置里实际有内容的后端 id
    pub present: Vec<String>,
}

const LIGHT_SKINS: [&str; 9] = [
    "nord-light",
    "litera",
    "cosmo",
    "flatly",
    "journal",
    "lumen",
    "minty",
    "sandstone",
    "yeti",
];

fn as_str(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn section<'a>(root: &'a Value, key: &str) -> &'a Value {
    root.get(key).unwrap_or(&Value::Null)
}

/// 取密钥：优先 `{enc_key}`，否则退回 `{plain_key}` 明文
fn secret(
    obj: &Value,
    enc_key: &str,
    plain_key: &str,
    label: &str,
    failed: &mut Vec<String>,
) -> String {
    if let Some(enc) = as_str(obj, enc_key) {
        return match crypto::open(&enc) {
            Some(v) => v,
            None => {
                failed.push(label.to_string());
                String::new()
            }
        };
    }
    as_str(obj, plain_key).unwrap_or_default()
}

fn map_theme(name: &str) -> (Theme, Accent) {
    let n = name.trim().to_ascii_lowercase();
    if LIGHT_SKINS.contains(&n.as_str()) {
        (Theme::Light, Accent::Blue)
    } else if n.is_empty() {
        (Theme::Dark, Accent::Blue)
    } else {
        // darkly / superhero / cyborg / vapor 等深色系统一落到新默认深色
        (Theme::Dark, Accent::Blue)
    }
}

fn parse_geometry(s: &str) -> Option<WindowState> {
    // 形如 1280x840+10+10 / 1280x840-10-10
    let (wh, rest) = s.split_once('x')?;
    let w: u32 = wh.trim().parse().ok()?;
    let mut num = String::new();
    let mut parts: Vec<String> = Vec::new();
    for ch in rest.chars() {
        match ch {
            '+' | '-' => {
                if !num.is_empty() {
                    parts.push(num.clone());
                    num.clear();
                }
                num.push(ch);
            }
            c if c.is_ascii_digit() => num.push(c),
            _ => return None,
        }
    }
    if !num.is_empty() {
        parts.push(num);
    }
    if parts.is_empty() {
        return None;
    }
    let h: u32 = parts[0].trim_start_matches('+').parse().ok()?;
    let x = parts.get(1).and_then(|v| v.parse::<i32>().ok());
    let y = parts.get(2).and_then(|v| v.parse::<i32>().ok());
    // 旧版只存几何；窗口行为字段用默认值（全关）
    Some(WindowState {
        w,
        h,
        x,
        y,
        ..WindowState::default()
    })
}

fn backend_from_legacy(name: &str) -> String {
    match name {
        "百度翻译" | "百度大模型" => "baidu".into(),
        "腾讯云机器翻译" => "tencent".into(),
        "阿里云机器翻译" => "alicloud".into(),
        "彩云小译" => "caiyun".into(),
        "硅基流动" => "siliconflow".into(),
        "LM Studio 本地" => "lmstudio".into(),
        other if other.starts_with("自定义·") => {
            format!("custom:{}", other.trim_start_matches("自定义·"))
        }
        other => other.to_string(),
    }
}

/// 读取并归一化旧配置
pub fn read_legacy() -> Option<Legacy> {
    let path = paths::legacy_config_path();
    let text = std::fs::read_to_string(&path).ok()?;
    let root: Value = serde_json::from_str(&text).ok()?;

    let mut cfg = AppConfig::default();
    let mut failed: Vec<String> = Vec::new();
    let mut present: Vec<String> = Vec::new();

    if let Some(b) = as_str(&root, "backend") {
        cfg.backend = backend_from_legacy(&b);
    }
    if let Some(v) = as_str(&root, "from") {
        cfg.from = lang::normalize(&v);
    }
    if let Some(v) = as_str(&root, "to") {
        cfg.to = lang::normalize(&v);
    }
    if let Some(t) = as_str(&root, "theme") {
        let (theme, accent) = map_theme(&t);
        cfg.theme = theme;
        cfg.accent = accent;
    }
    if let Some(n) = root.get("max_tokens").and_then(|v| v.as_u64()) {
        if n > 0 {
            cfg.max_tokens = n as u32;
        }
    }
    if let Some(sys) = as_str(&root, "system") {
        cfg.system = sys;
    }
    if let Some(g) = as_str(&root, "geometry") {
        if let Some(ws) = parse_geometry(&g) {
            cfg.window = ws;
        }
    }

    // 百度
    let b = section(&root, "baidu");
    let appid = as_str(b, "appid").unwrap_or_default();
    let key = secret(b, "appkey_enc", "appkey", "baidu.appkey", &mut failed);
    if !appid.is_empty() || !key.is_empty() {
        cfg.providers.baidu = BaiduConfig {
            appid,
            secret: key,
            mode: as_str(b, "mode").unwrap_or_else(|| "llm".into()),
        };
        present.push("baidu".into());
    }

    // 硅基流动
    let sf = section(&root, "siliconflow");
    let sf_key = secret(sf, "api_key_enc", "api_key", "siliconflow.api_key", &mut failed);
    let sf_base = as_str(sf, "base_url");
    let sf_model = as_str(sf, "model");
    if !sf_key.is_empty() || sf_base.is_some() || sf_model.is_some() {
        cfg.providers.siliconflow = SiliconflowConfig {
            api_key: sf_key,
            base_url: sf_base.unwrap_or_else(|| "https://api.siliconflow.cn/v1".into()),
            model: sf_model.unwrap_or_default(),
        };
        present.push("siliconflow".into());
    }

    // LM Studio
    let lm = section(&root, "lmstudio");
    let lm_base = as_str(lm, "base_url");
    let lm_model = as_str(lm, "model");
    if lm_base.is_some() || lm_model.is_some() {
        cfg.providers.lmstudio.base_url =
            lm_base.unwrap_or_else(|| "http://localhost:1234/v1".into());
        cfg.providers.lmstudio.model = lm_model.unwrap_or_default();
        present.push("lmstudio".into());
    }

    // 腾讯云
    let tc = section(&root, "tencent");
    let tc_id = as_str(tc, "secret_id").unwrap_or_default();
    let tc_key = secret(tc, "secret_key_enc", "secret_key", "tencent.secret_key", &mut failed);
    if !tc_id.is_empty() || !tc_key.is_empty() {
        cfg.providers.tencent = TencentConfig {
            secret_id: tc_id,
            secret_key: tc_key,
            region: as_str(tc, "region").unwrap_or_else(|| "ap-guangzhou".into()),
        };
        present.push("tencent".into());
    }

    // 阿里云
    let ali = section(&root, "alicloud");
    let ali_id = as_str(ali, "access_key_id").unwrap_or_default();
    let ali_key = secret(
        ali,
        "access_key_secret_enc",
        "access_key_secret",
        "alicloud.access_key_secret",
        &mut failed,
    );
    if !ali_id.is_empty() || !ali_key.is_empty() {
        cfg.providers.alicloud.access_key_id = ali_id;
        cfg.providers.alicloud.access_key_secret = ali_key;
        present.push("alicloud".into());
    }

    // 彩云
    let cy = section(&root, "caiyun");
    let cy_token = secret(cy, "token_enc", "token", "caiyun.token", &mut failed);
    if !cy_token.is_empty() {
        cfg.providers.caiyun = CaiyunConfig { token: cy_token };
        present.push("caiyun".into());
    }

    // 自定义平台：新结构优先，兼容更早的单一 custom{}
    let mut platforms: Vec<CustomPlatform> = Vec::new();
    if let Some(list) = root.get("custom_platforms").and_then(|v| v.as_array()) {
        for (i, p) in list.iter().enumerate() {
            let label = format!("custom_platforms[{i}].api_key");
            let key = secret(p, "api_key_enc", "api_key", &label, &mut failed);
            let name = as_str(p, "name").unwrap_or_else(|| format!("平台{}", i + 1));
            platforms.push(CustomPlatform {
                name,
                base_url: as_str(p, "base_url").unwrap_or_default(),
                api_key: key,
                model: as_str(p, "model").unwrap_or_default(),
            });
        }
    }
    if platforms.is_empty() {
        let cu = section(&root, "custom");
        let key = secret(cu, "api_key_enc", "api_key", "custom.api_key", &mut failed);
        let base = as_str(cu, "base_url").unwrap_or_default();
        let model = as_str(cu, "model").unwrap_or_default();
        if !key.is_empty() || !base.is_empty() || !model.is_empty() {
            platforms.push(CustomPlatform {
                name: "自定义".into(),
                base_url: base,
                api_key: key,
                model,
            });
        }
    }
    for p in &platforms {
        present.push(format!("custom:{}", p.name));
    }
    cfg.custom_platforms = platforms;

    // 模型候选：旧版 custom_models + models{siliconflow,lmstudio}
    if let Some(obj) = root.get("custom_models").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if let Some(arr) = v.as_array() {
                let list: Vec<String> = arr
                    .iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect();
                if !list.is_empty() {
                    cfg.models.insert(format!("custom:{k}"), list);
                }
            }
        }
    }
    if let Some(obj) = root.get("models").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if let Some(arr) = v.as_array() {
                let list: Vec<String> = arr
                    .iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect();
                if !list.is_empty() {
                    cfg.models.insert(k.clone(), list);
                }
            }
        }
    }

    cfg.normalize();
    Some(Legacy {
        cfg,
        undecryptable: failed,
        present,
    })
}

pub fn preview() -> Option<LegacyPreview> {
    let legacy = read_legacy()?;
    let cfg = &legacy.cfg;
    let has = |id: &str| legacy.present.iter().any(|p| p == id);

    let mut fields = Vec::new();
    fields.push(PreviewField {
        label: "当前后端".into(),
        value: cfg.backend.clone(),
        sensitive: false,
    });
    fields.push(PreviewField {
        label: "语言方向".into(),
        value: format!("{} → {}", cfg.from, cfg.to),
        sensitive: false,
    });
    fields.push(PreviewField {
        label: "主题".into(),
        value: match cfg.theme {
            Theme::Light => "浅色".into(),
            _ => "深色".into(),
        },
        sensitive: false,
    });
    if !cfg.system.is_empty() {
        let mut short: String = cfg.system.chars().take(38).collect();
        if cfg.system.chars().count() > 38 {
            short.push('…');
        }
        fields.push(PreviewField {
            label: "系统提示词".into(),
            value: short,
            sensitive: false,
        });
    }
    fields.push(PreviewField {
        label: "最大输出 token".into(),
        value: cfg.max_tokens.to_string(),
        sensitive: false,
    });

    for (id, label) in [
        ("baidu", "百度翻译"),
        ("tencent", "腾讯云机器翻译"),
        ("alicloud", "阿里云机器翻译"),
        ("caiyun", "彩云小译"),
        ("siliconflow", "硅基流动"),
        ("lmstudio", "LM Studio 本地"),
    ] {
        if has(id) {
            fields.push(PreviewField {
                label: label.into(),
                value: "已配置".into(),
                sensitive: false,
            });
        }
    }

    let platforms = cfg
        .custom_platforms
        .iter()
        .map(|p| PreviewPlatform {
            name: p.name.clone(),
            base_url: p.base_url.clone(),
            model: p.model.clone(),
            has_key: !p.api_key.is_empty(),
            key_decryptable: !p.api_key.is_empty(),
        })
        .collect();

    Some(LegacyPreview {
        path: paths::legacy_config_path().to_string_lossy().to_string(),
        fields,
        platforms,
        undecryptable: legacy.undecryptable.clone(),
    })
}

/// 把旧配置按用户选择合并进当前配置（返回新的完整配置与导入项计数）
pub fn import(options: &ImportOptions, current: &AppConfig) -> Result<(AppConfig, usize), String> {
    let legacy = read_legacy().ok_or_else(|| "未找到可导入的旧版配置".to_string())?;
    let src = &legacy.cfg;
    let mut out = current.clone();
    let mut n = 0usize;

    if options.import_settings {
        out.backend = src.backend.clone();
        out.from = src.from.clone();
        out.to = src.to.clone();
        out.theme = src.theme;
        out.accent = src.accent;
        out.max_tokens = src.max_tokens;
        if !src.system.is_empty() {
            // 旧版存的是整段提示词（角色句写死了方向），导入时剥成「附加要求」
            out.system = prompt::migrate_legacy_system(&src.system).unwrap_or_else(|| src.system.clone());
        }
        // 只搬几何：`src.window` 的行为字段（置顶/贴边收起）来自 `WindowState::default()`，
        // 整块覆盖会把用户当前的窗口开关重置成「全关」
        out.window.w = src.window.w;
        out.window.h = src.window.h;
        out.window.x = src.window.x;
        out.window.y = src.window.y;
        n += 1;
    }

    let wanted = |id: &str| options.backends.is_empty() || options.backends.iter().any(|b| b == id);

    if wanted("baidu") && !src.providers.baidu.appid.is_empty() {
        out.providers.baidu = src.providers.baidu.clone();
        n += 1;
    }
    if wanted("siliconflow") && !src.providers.siliconflow.api_key.is_empty() {
        out.providers.siliconflow = src.providers.siliconflow.clone();
        n += 1;
    }
    if wanted("lmstudio") {
        out.providers.lmstudio = src.providers.lmstudio.clone();
        n += 1;
    }
    if wanted("tencent") && !src.providers.tencent.secret_id.is_empty() {
        out.providers.tencent = src.providers.tencent.clone();
        n += 1;
    }
    if wanted("alicloud") && !src.providers.alicloud.access_key_id.is_empty() {
        out.providers.alicloud = src.providers.alicloud.clone();
        n += 1;
    }
    if wanted("caiyun") && !src.providers.caiyun.token.is_empty() {
        out.providers.caiyun = src.providers.caiyun.clone();
        n += 1;
    }

    if options.import_platforms && !src.custom_platforms.is_empty() {
        out.custom_platforms = src.custom_platforms.clone();
        n += 1;
    }

    for (k, v) in &src.models {
        out.models.insert(k.clone(), v.clone());
        n += 1;
    }

    out.legacy_imported = true;
    out.normalize();
    Ok((out, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_themes() {
        assert_eq!(map_theme("darkly").0, Theme::Dark);
        assert_eq!(map_theme("nord-light").0, Theme::Light);
        assert_eq!(map_theme("").0, Theme::Dark);
    }

    #[test]
    fn parses_geometry() {
        let ws = parse_geometry("1280x840+10+20").unwrap();
        assert_eq!((ws.w, ws.h, ws.x, ws.y), (1280, 840, Some(10), Some(20)));
        let ws2 = parse_geometry("1000x900-5-6").unwrap();
        assert_eq!((ws2.x, ws2.y), (Some(-5), Some(-6)));
    }

    #[test]
    fn normalizes_backend_names() {
        assert_eq!(backend_from_legacy("百度大模型"), "baidu");
        assert_eq!(backend_from_legacy("自定义·我的"), "custom:我的");
    }

    #[test]
    fn resolves_three_secret_shapes() {
        let mut failed = Vec::new();
        let v: Value = serde_json::json!({ "token_enc": "PLAIN:abc" });
        assert_eq!(secret(&v, "token_enc", "token", "x", &mut failed), "abc");

        let v2: Value = serde_json::json!({ "token": "raw" });
        assert_eq!(secret(&v2, "token_enc", "token", "x", &mut failed), "raw");

        let sealed = crypto::seal("sk-1").0;
        let v3: Value = serde_json::json!({ "token_enc": sealed });
        assert_eq!(secret(&v3, "token_enc", "token", "x", &mut failed), "sk-1");
        assert!(failed.is_empty());
    }
}
