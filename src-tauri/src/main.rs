// Windows 发布版不弹控制台窗口
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // 便携版依赖系统 WebView2；缺失时给明确提示而不是静默无反应
    if !next_translater_lib::webview2::ensure() {
        std::process::exit(1);
    }
    next_translater_lib::run();
}
