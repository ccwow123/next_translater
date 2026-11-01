use crate::paths;
use crate::store::atomic;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub struct FileReadResult {
    pub path: String,
    pub text: String,
}

#[tauri::command]
pub fn file_read(path: String) -> Result<FileReadResult, String> {
    let p = Path::new(&path);
    let text = atomic::read_text(p).map_err(|e| format!("读取失败: {e}"))?;
    Ok(FileReadResult { path, text })
}

#[tauri::command]
pub fn file_write(path: String, text: String) -> Result<(), String> {
    atomic::write_atomic(Path::new(&path), &text).map_err(|e| format!("写入失败: {e}"))
}

/// 用系统默认程序打开文件（找不到文件就退回到打开所在目录）
#[tauri::command]
pub fn path_open(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(format!("文件不存在：{path}"));
    }
    std::process::Command::new("explorer")
        .arg(p.as_os_str())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 在资源管理器中定位文件；路径不存在则打开其父目录
#[tauri::command]
pub fn path_reveal(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if p.is_dir() {
        return std::process::Command::new("explorer")
            .arg(p.as_os_str())
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string());
    }
    let arg = format!("/select,{}", p.to_string_lossy());
    std::process::Command::new("explorer")
        .arg(arg)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 桌面上的报告落点，供批量翻译结束后提示用
#[tauri::command]
pub fn desktop_report_path() -> String {
    let name = format!(
        "翻译报告_{}.txt",
        chrono::Local::now().format("%Y%m%d_%H%M%S")
    );
    paths::desktop_dir()
        .join(name)
        .to_string_lossy()
        .to_string()
}
