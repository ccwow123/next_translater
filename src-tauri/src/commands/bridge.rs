//! 对外桥的界面支持：把编译期嵌入的协议说明、启动信息交给前端展示。

/// 协议说明全文 + 当前 exe 的绝对路径。
///
/// 前端要拼一句「用这个 exe 加 --bridge 启动」，所以这里把 exe 路径一并给出，
/// 用户不用自己去猜。mcp_config 是给 AI 助手的接入配置，路径由 serde_json
/// 负责转义（Windows 反斜杠），前端只负责展示与复制。
#[tauri::command]
pub fn bridge_doc() -> BridgeDoc {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let mcp_config = serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {
            "next-translater": {
                "command": exe,
                "args": [crate::mcp::MCP_FLAG]
            }
        }
    }))
    .unwrap_or_default();

    BridgeDoc {
        doc: crate::bridge::BRIDGE_DOC.to_string(),
        exe,
        flag: crate::bridge::FLAG.to_string(),
        mcp_config,
    }
}

#[derive(serde::Serialize)]
pub struct BridgeDoc {
    pub doc: String,
    pub exe: String,
    pub flag: String,
    /// 可直接粘贴到 AI 助手配置文件的 MCP 接入片段（含真实 exe 路径）
    pub mcp_config: String,
}
