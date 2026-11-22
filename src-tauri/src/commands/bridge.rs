//! 对外桥的界面支持：把编译期嵌入的协议说明交给前端展示。

/// 协议说明全文 + 当前 exe 的绝对路径。
///
/// 前端要拼一句「用这个 exe 加 --bridge 启动」，所以这里把 exe 路径一并给出，
/// 用户不用自己去猜。
#[tauri::command]
pub fn bridge_doc() -> BridgeDoc {
    BridgeDoc {
        doc: crate::bridge::BRIDGE_DOC.to_string(),
        exe: std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        flag: crate::bridge::FLAG.to_string(),
    }
}

#[derive(serde::Serialize)]
pub struct BridgeDoc {
    pub doc: String,
    pub exe: String,
    pub flag: String,
}
