//! 调试用：把旧配置直接导入并落盘，省去手点弹窗。
//! 用法：cargo run --example seed_config

use next_translater_lib::store::{
    config,
    migrate::{self, ImportOptions},
    schema::AppConfig,
};

fn main() {
    let opts = ImportOptions {
        backends: vec![],
        import_settings: true,
        import_platforms: true,
    };
    match migrate::import(&opts, &AppConfig::default()) {
        Ok((cfg, n)) => match config::save(&cfg) {
            Ok(()) => println!(
                "已导入 {n} 项并写入 {}",
                next_translater_lib::paths::config_path().display()
            ),
            Err(e) => println!("保存失败: {e}"),
        },
        Err(e) => println!("导入失败: {e}"),
    }
}
