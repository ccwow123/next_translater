//! 原子写：tmp + rename，失败重试 3 次。
//! 针对 Windows 上杀毒/索引服务短暂占用导致的 PermissionError（旧版 fsio.py 的教训）。

use std::fs;
use std::io::Write;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

pub fn write_atomic(path: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("tmp")
    ));

    let mut last_err = None;
    for attempt in 0..3 {
        let result = (|| -> std::io::Result<()> {
            {
                let mut f = fs::File::create(&tmp)?;
                f.write_all(contents.as_bytes())?;
                f.flush()?;
                f.sync_all()?;
            }
            fs::rename(&tmp, path)?;
            Ok(())
        })();

        match result {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                sleep(Duration::from_millis(50 * (attempt + 1) as u64));
            }
        }
    }

    let _ = fs::remove_file(&tmp);
    Err(last_err.unwrap_or_else(|| std::io::Error::other("写入失败")))
}

/// 读文本文件：UTF-8 → UTF-8-SIG 回退，并把换行统一成 \n。
/// 换行归一很关键：旧版 Python 用文本模式打开，universal newlines 会把 CRLF 折叠成 LF，
/// 分块结果依赖这一点（否则每行都会多带一个 \r）。
pub fn read_text(path: &Path) -> std::io::Result<String> {
    let bytes = fs::read(path)?;
    let raw = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).to_string(),
    };
    Ok(normalize_newlines(&raw))
}

/// 统一换行：CRLF / CR → LF，并去掉开头的 BOM
pub fn normalize_newlines(text: &str) -> String {
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    stripped.replace("\r\n", "\n").replace('\r', "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_back() {
        let dir = std::env::temp_dir().join("next-translater-test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("a.json");
        write_atomic(&p, "{\"x\":1}").unwrap();
        assert_eq!(read_text(&p).unwrap(), "{\"x\":1}");
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn normalizes_crlf_and_bom() {
        assert_eq!(normalize_newlines("a\r\nb\rc"), "a\nb\nc");
        assert_eq!(normalize_newlines("\u{feff}a"), "a");
    }
}
