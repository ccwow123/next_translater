//! 所有落盘位置集中在这里。便携版也写 %APPDATA%，保证升级/换目录不丢配置。

use std::path::PathBuf;

const APP_DIR: &str = "com.files.next-translater";

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// %APPDATA%\com.files.next-translater
pub fn app_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(|v| PathBuf::from(v).join(APP_DIR))
        .unwrap_or_else(|| home().join(".config").join(APP_DIR))
}

pub fn config_path() -> PathBuf {
    app_dir().join("config.json")
}

pub fn logs_dir() -> PathBuf {
    app_dir().join("logs")
}

/// 旧版配置（只读，永不写入）
pub fn legacy_config_path() -> PathBuf {
    home().join(".translate_gui_config.json")
}

pub fn desktop_dir() -> PathBuf {
    // 优先 OneDrive 重定向后的桌面，再退回 ~/Desktop
    if let Some(v) = std::env::var_os("OneDrive") {
        let p = PathBuf::from(v).join("Desktop");
        if p.is_dir() {
            return p;
        }
    }
    let p = home().join("Desktop");
    if p.is_dir() {
        p
    } else {
        home()
    }
}

pub fn ensure_dirs() -> std::io::Result<()> {
    std::fs::create_dir_all(app_dir())?;
    std::fs::create_dir_all(logs_dir())?;
    Ok(())
}
