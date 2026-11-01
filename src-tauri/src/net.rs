//! 共享 HTTP 客户端。native-tls 在 Windows 上走 schannel，与旧版 urllib 行为一致。

use reqwest::Client;
use std::sync::OnceLock;
use std::time::Duration;

static CLIENT: OnceLock<Client> = OnceLock::new();

pub fn client() -> &'static Client {
    CLIENT.get_or_init(|| {
        Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .pool_idle_timeout(Duration::from_secs(60))
            .user_agent(concat!("next-translater/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| Client::new())
    })
}

/// 统一的错误串：只带状态码与截断后的正文，绝不带请求头
pub fn describe(code: u16, body: &str) -> String {
    let short: String = body.chars().take(300).collect();
    format!("HTTP {code}: {short}")
}
