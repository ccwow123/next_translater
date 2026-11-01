use crate::logging::{self, LogLine};

#[tauri::command]
pub fn logs_tail(n: usize) -> Vec<LogLine> {
    logging::tail(n.clamp(1, 5000))
}

#[tauri::command]
pub fn logs_open_dir() -> Result<(), String> {
    logging::open_dir()
}
