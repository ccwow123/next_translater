use crate::state::AppState;
use crate::store::{
    config as config_store,
    migrate::{self, ImportOptions, ImportResult, LegacyPreview},
    schema::AppConfig,
};
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct ConfigLoadResult {
    config: AppConfig,
    decrypt_failures: Vec<String>,
}

#[tauri::command]
pub fn config_load(state: State<'_, AppState>) -> ConfigLoadResult {
    ConfigLoadResult {
        config: state.config(),
        decrypt_failures: state.decrypt_failures.clone(),
    }
}

#[tauri::command]
pub fn config_save(state: State<'_, AppState>, config: AppConfig) -> Result<(), String> {
    config_store::save(&config)?;
    state.replace_config(config);
    Ok(())
}

/// 扫描旧版配置；不存在则返回 null，前端安静跳过
#[tauri::command]
pub fn config_import_preview() -> Option<LegacyPreview> {
    migrate::preview()
}

#[tauri::command]
pub fn config_import(
    state: State<'_, AppState>,
    options: ImportOptions,
) -> Result<ImportResult, String> {
    let current = state.config();
    let (cfg, imported) = migrate::import(&options, &current)?;
    config_store::save(&cfg)?;
    state.replace_config(cfg.clone());
    Ok(ImportResult { config: cfg, imported })
}

/// 用户选择「暂不导入」：打标记，以后不再弹窗
#[tauri::command]
pub fn config_dismiss_legacy(state: State<'_, AppState>) -> Result<(), String> {
    let mut cfg = state.config();
    cfg.legacy_imported = true;
    config_store::save(&cfg)?;
    state.replace_config(cfg);
    Ok(())
}
