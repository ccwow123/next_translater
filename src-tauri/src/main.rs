// Windows 发布版不弹控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 桥模式必须最先判断，且在任何 Tauri 初始化之前：
    // 单实例插件会让第二次启动把参数转给已有窗口后自己退出，
    // 若先初始化 Tauri，App 开着时桥会被直接掐死。
    //
    // 发布版是 windows_subsystem="windows"（无控制台窗口），但由外部程序
    // 以管道方式启动时，stdin/stdout 是继承来的句柄，收发照常工作。
    if std::env::args().any(|a| a == next_translater_lib::bridge::FLAG) {
        next_translater_lib::bridge::run();
        return;
    }

    // MCP 模式：给 AI 助手直接调用，同样必须在 Tauri 初始化前拦下
    if std::env::args().any(|a| a == next_translater_lib::mcp::MCP_FLAG) {
        next_translater_lib::mcp::run();
        return;
    }

    // 便携版依赖系统 WebView2；缺失时给明确提示而不是静默无反应
    if !next_translater_lib::webview2::ensure() {
        std::process::exit(1);
    }
    next_translater_lib::run();
}
