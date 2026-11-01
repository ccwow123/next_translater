//! WebView2 运行时探测。
//!
//! 便携版不打包 fixed-version runtime，依赖系统已安装的 Evergreen 运行时。
//! Win11 自带，Win10 多数已随 Edge 安装；真缺失时给一个明确的弹窗，而不是双击无反应。

use std::path::{Path, PathBuf};

const DOWNLOAD_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

#[cfg(windows)]
fn candidates() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(pf) = std::env::var_os("ProgramFiles(x86)") {
        roots.push(PathBuf::from(pf));
    }
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        roots.push(PathBuf::from(pf));
    }
    roots
        .into_iter()
        .map(|r| r.join("Microsoft").join("EdgeWebView").join("Application"))
        .collect()
}

#[cfg(windows)]
pub fn present() -> bool {
    for dir in candidates() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten() {
                let exe = e.path().join("msedgewebview2.exe");
                if exe.is_file() {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(windows)]
fn message_box(text: &str) {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, utype: u32) -> i32;
    }

    let to_wide = |s: &str| -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    };
    let text_w = to_wide(text);
    let cap_w = to_wide("自由翻译器");
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text_w.as_ptr(),
            cap_w.as_ptr(),
            0x0000_0010, // MB_ICONERROR
        );
    }
}

/// 启动早期调用。返回 false 表示环境不满足，调用方应直接退出。
#[cfg(windows)]
pub fn ensure() -> bool {
    if present() {
        return true;
    }
    message_box(&format!(
        "未检测到 Microsoft Edge WebView2 运行时，应用无法启动。\n\n\
         请安装「WebView2 Runtime（Evergreen Bootstrapper）」后重试：\n\
         {DOWNLOAD_URL}\n\n\
         Windows 11 已自带该运行时；若你已安装但仍看到本提示，请确认\
         Program Files 下的 EdgeWebView 目录是否完整。"
    ));
    false
}

#[cfg(not(windows))]
pub fn ensure() -> bool {
    true
}

#[allow(dead_code)]
fn _unused(p: &Path) -> &Path {
    p
}
