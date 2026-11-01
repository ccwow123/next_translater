use crate::store::{config as config_store, schema::AppConfig};
use std::sync::RwLock;

pub struct AppState {
    config: RwLock<AppConfig>,
    /// 加载时解密失败的字段，首次启动后由 UI 提示用户重填
    pub decrypt_failures: Vec<String>,
}

impl AppState {
    pub fn new() -> Self {
        let (cfg, failures) = config_store::load();
        Self {
            config: RwLock::new(cfg),
            decrypt_failures: failures,
        }
    }

    pub fn config(&self) -> AppConfig {
        self.config
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn replace_config(&self, cfg: AppConfig) {
        if let Ok(mut g) = self.config.write() {
            *g = cfg;
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
