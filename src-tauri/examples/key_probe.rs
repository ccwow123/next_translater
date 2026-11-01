//! 打印旧配置中各密钥的指纹（长度 / md5 前 12 位 / 尾 4 位），用于与
//! tools/verify_key.py 的输出逐项比对，确认 Rust 的 DPAPI 解密与旧 Python 一致。

use next_translater_lib::providers::sign::md5_hex;
use next_translater_lib::store::migrate;

fn fp(name: &str, value: &str) {
    if value.is_empty() {
        println!("  {name:<28} <空>");
        return;
    }
    let chars: Vec<char> = value.chars().collect();
    let tail: String = chars[chars.len().saturating_sub(4)..].iter().collect();
    println!(
        "  {name:<28} len={:<4} md5={} tail={}",
        chars.len(),
        &md5_hex(value)[..12],
        tail
    );
}

fn main() {
    let legacy = migrate::read_legacy().expect("旧配置不存在");
    let p = &legacy.cfg.providers;
    println!("旧配置: {}", next_translater_lib::paths::legacy_config_path().display());
    fp("baidu", &p.baidu.secret);
    fp("siliconflow", &p.siliconflow.api_key);
    fp("tencent", &p.tencent.secret_key);
    fp("alicloud", &p.alicloud.access_key_secret);
    fp("caiyun", &p.caiyun.token);
    for c in &legacy.cfg.custom_platforms {
        fp(&format!("custom.{}", c.name), &c.api_key);
    }
}
