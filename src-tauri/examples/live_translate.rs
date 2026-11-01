//! 真实链路自检：迁移旧配置 → 解析后端 → 分块翻译一段 Markdown。
//! 用法：cargo run --example live_translate [后端id]
//! 默认后端 custom:智谱（来自旧配置，模型 glm-4.5-air）。

use next_translater_lib::providers::{self, TranslateOne};
use next_translater_lib::store::{
    migrate::{self, ImportOptions},
    schema::AppConfig,
};
use next_translater_lib::text::preserve::{self, Hooks};
use std::collections::HashMap;

const SAMPLE: &str = "# Probe Runner

This paragraph exists to verify that block splitting keeps its shape.

- first item
- second item

> a quoted line

| key | value |
| --- | --- |
| one | 1 |

```rust
fn untouched() {}
```

Closing paragraph.";

#[tokio::main]
async fn main() {
    let backend = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "custom:智谱".to_string());

    let opts = ImportOptions {
        backends: vec![],
        import_settings: true,
        import_platforms: true,
    };
    let (cfg, n) = migrate::import(&opts, &AppConfig::default()).expect("旧配置导入失败");
    println!("导入项数: {n}");

    let target = match providers::resolve(&cfg, &backend) {
        Ok(t) => t,
        Err(e) => {
            println!("后端不可用: {e}");
            return;
        }
    };
    println!("后端: {}", target.label);

    let tf = |chunk: String| {
        let target = target.clone();
        async move {
            providers::translate_one(
                &target,
                TranslateOne {
                    text: &chunk,
                    from: "英文",
                    to: "中文",
                    system: "",
                    max_tokens: 1024,
                },
            )
            .await
        }
    };

    let mut cache = HashMap::new();
    let hooks = Hooks::default();
    match preserve::preserve_translate(SAMPLE, tf, &mut cache, &hooks, None).await {
        Ok(out) => {
            println!("--- 译文 ---\n{}", out.text);
            let (a, b) = preserve::segment_counts(SAMPLE, &out.text);
            println!("--- 段落数：原文 {a} / 译文 {b} ---");
        }
        Err(e) => println!("翻译失败: {e}"),
    }
}
