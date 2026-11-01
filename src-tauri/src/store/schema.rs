//! 磁盘契约。字段名与前端 `src/lib/types.ts` 一一对应，改动必须两边同步。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const CONFIG_VERSION: u32 = 3;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
    System,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::Dark
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    Blue,
    Violet,
    Teal,
    Amber,
    Rose,
}

impl Default for Accent {
    fn default() -> Self {
        Accent::Blue
    }
}

fn default_backend() -> String {
    "siliconflow".into()
}
fn default_from() -> String {
    "自动检测".into()
}
fn default_to() -> String {
    "中文".into()
}
fn default_max_tokens() -> u32 {
    4096
}
fn default_retry() -> u32 {
    2
}
fn default_parallel() -> u32 {
    3
}
fn default_region() -> String {
    "ap-guangzhou".into()
}
fn default_sf_base() -> String {
    "https://api.siliconflow.cn/v1".into()
}
fn default_lm_base() -> String {
    "http://localhost:1234/v1".into()
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct BaiduConfig {
    pub appid: String,
    pub secret: String,
    /// "llm" 走大模型端点，"general" 走通用翻译端点
    pub mode: String,
}

impl BaiduConfig {
    fn normalize(&mut self) {
        if self.mode.is_empty() {
            self.mode = "llm".into();
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct SiliconflowConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
}

impl Default for SiliconflowConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: default_sf_base(),
            model: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct LmStudioConfig {
    pub base_url: String,
    pub model: String,
}

impl Default for LmStudioConfig {
    fn default() -> Self {
        Self {
            base_url: default_lm_base(),
            model: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct TencentConfig {
    pub secret_id: String,
    pub secret_key: String,
    pub region: String,
}

impl Default for TencentConfig {
    fn default() -> Self {
        Self {
            secret_id: String::new(),
            secret_key: String::new(),
            region: default_region(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct AliyunConfig {
    pub access_key_id: String,
    pub access_key_secret: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct CaiyunConfig {
    pub token: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Providers {
    pub baidu: BaiduConfig,
    pub siliconflow: SiliconflowConfig,
    pub lmstudio: LmStudioConfig,
    pub tencent: TencentConfig,
    pub alicloud: AliyunConfig,
    pub caiyun: CaiyunConfig,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct CustomPlatform {
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct WindowState {
    pub w: u32,
    pub h: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            w: 1280,
            h: 840,
            x: None,
            y: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AppConfig {
    pub version: u32,
    pub backend: String,
    pub from: String,
    pub to: String,
    pub theme: Theme,
    pub accent: Accent,
    pub max_tokens: u32,
    pub retry: u32,
    pub parallel: u32,
    pub system: String,
    pub window: WindowState,
    pub providers: Providers,
    pub custom_platforms: Vec<CustomPlatform>,
    /// 键：siliconflow / lmstudio / custom:<平台名>
    pub models: BTreeMap<String, Vec<String>>,
    /// 旧配置是否已导入过，导入后永不再弹窗
    pub legacy_imported: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            backend: default_backend(),
            from: default_from(),
            to: default_to(),
            theme: Theme::default(),
            accent: Accent::default(),
            max_tokens: default_max_tokens(),
            retry: default_retry(),
            parallel: default_parallel(),
            system: String::new(),
            window: WindowState::default(),
            providers: Providers::default(),
            custom_platforms: Vec::new(),
            models: BTreeMap::new(),
            legacy_imported: false,
        }
    }
}

impl AppConfig {
    /// 读取后做一次轻量归一，避免前端拿到半成品结构
    pub fn normalize(&mut self) {
        self.version = CONFIG_VERSION;
        if self.max_tokens == 0 {
            self.max_tokens = default_max_tokens();
        }
        if self.parallel == 0 {
            self.parallel = default_parallel();
        }
        if self.providers.siliconflow.base_url.is_empty() {
            self.providers.siliconflow.base_url = default_sf_base();
        }
        if self.providers.lmstudio.base_url.is_empty() {
            self.providers.lmstudio.base_url = default_lm_base();
        }
        if self.providers.tencent.region.is_empty() {
            self.providers.tencent.region = default_region();
        }
        self.providers.baidu.normalize();
    }
}
