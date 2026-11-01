//! 调试用：读一遍真实的旧版配置，打印可导入项（不含任何密钥明文）。
//! 用法：cargo run --example legacy_probe

fn main() {
    match next_translater_lib::store::migrate::preview() {
        Some(p) => {
            println!("旧配置路径: {}", p.path);
            println!("--- 可导入项 ---");
            for f in &p.fields {
                println!("  {} = {}", f.label, f.value);
            }
            if !p.platforms.is_empty() {
                println!("--- 自定义平台 ---");
                for pl in &p.platforms {
                    println!(
                        "  {} | {} | model={} | 有密钥={} 可解密={}",
                        pl.name, pl.base_url, pl.model, pl.has_key, pl.key_decryptable
                    );
                }
            }
            if !p.undecryptable.is_empty() {
                println!("--- 无法解密（需重填）---");
                for u in &p.undecryptable {
                    println!("  {u}");
                }
            }
        }
        None => println!("未找到旧版配置（或无法解析）"),
    }
}
