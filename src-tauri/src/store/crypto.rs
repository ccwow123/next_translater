//! Windows DPAPI 加解密。
//!
//! 直接按 Win32 ABI 声明 `CryptProtectData` / `CryptUnprotectData`，不引入 windows crate。
//! 与旧版 Python `utils/secure.py` 完全兼容：无附加熵、flag=0、输出 base64。
//! 旧配置里的 `*_enc` 字段就是"裸 blob 的 base64"，可被这里直接解开。

pub const PREFIX: &str = "dpapi:v1:";

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    pub fn protect(plain: &str) -> Option<Vec<u8>> {
        let bytes = plain.as_bytes();
        let in_blob = DataBlob {
            cb_data: bytes.len() as u32,
            pb_data: bytes.as_ptr() as *mut u8,
        };
        let mut out = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &in_blob,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
                &mut out,
            )
        };
        if ok == 0 || out.pb_data.is_null() {
            return None;
        }
        let data = unsafe { std::slice::from_raw_parts(out.pb_data, out.cb_data as usize) }.to_vec();
        unsafe {
            LocalFree(out.pb_data as *mut c_void);
        }
        Some(data)
    }

    pub fn unprotect(blob: &[u8]) -> Option<Vec<u8>> {
        let in_blob = DataBlob {
            cb_data: blob.len() as u32,
            pb_data: blob.as_ptr() as *mut u8,
        };
        let mut out = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &in_blob,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
                &mut out,
            )
        };
        if ok == 0 || out.pb_data.is_null() {
            return None;
        }
        let data = unsafe { std::slice::from_raw_parts(out.pb_data, out.cb_data as usize) }.to_vec();
        unsafe {
            LocalFree(out.pb_data as *mut c_void);
        }
        Some(data)
    }
}

#[cfg(windows)]
pub fn encrypt(plain: &str) -> Option<String> {
    use base64::Engine as _;
    if plain.is_empty() {
        return Some(String::new());
    }
    imp::protect(plain).map(|b| format!("{PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(b)))
}

#[cfg(windows)]
pub fn decrypt(stored: &str) -> Option<String> {
    use base64::Engine as _;
    if stored.is_empty() {
        return Some(String::new());
    }
    let b64 = stored.strip_prefix(PREFIX).unwrap_or(stored);
    let blob = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let bytes = imp::unprotect(&blob)?;
    String::from_utf8(bytes).ok()
}

/// 非 Windows 环境（仅用于开发期 cargo check）：原样返回，不落任何密文
#[cfg(not(windows))]
pub fn encrypt(plain: &str) -> Option<String> {
    Some(plain.to_string())
}

#[cfg(not(windows))]
pub fn decrypt(stored: &str) -> Option<String> {
    Some(stored.trim_start_matches(PREFIX).to_string())
}

/// 明文 → 带前缀的密文；加密不可用时原样返回，调用方负责告警
pub fn seal(plain: &str) -> (String, bool) {
    if plain.is_empty() {
        return (String::new(), true);
    }
    match encrypt(plain) {
        Some(v) if !v.is_empty() => (v, true),
        _ => (plain.to_string(), false),
    }
}

/// 密文 / 旧式明文 → 明文。解不开时返回 None，由调用方置空并记 ERROR。
pub fn open(stored: &str) -> Option<String> {
    if stored.is_empty() {
        return Some(String::new());
    }
    // 旧版降级残留：显式标明是明文
    if let Some(rest) = stored.strip_prefix("PLAIN:") {
        return Some(rest.to_string());
    }
    // 新版/旧版 base64 密文都能走同一条解密路径
    if stored.starts_with(PREFIX) || looks_like_base64(stored) {
        if let Some(v) = decrypt(stored) {
            return Some(v);
        }
        return None;
    }
    Some(stored.to_string())
}

fn looks_like_base64(s: &str) -> bool {
    s.len() > 16
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '=')
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let plain = "sk-test-中文-1234";
        let sealed = encrypt(plain).expect("加密应成功");
        assert!(sealed.starts_with(PREFIX));
        assert_eq!(decrypt(&sealed).as_deref(), Some(plain));
    }

    #[test]
    fn open_accepts_legacy_plain_and_prefix() {
        assert_eq!(open("PLAIN:abc").as_deref(), Some("abc"));
        assert_eq!(open("").as_deref(), Some(""));
        let sealed = encrypt("xyz").unwrap();
        assert_eq!(open(&sealed).as_deref(), Some("xyz"));
    }
}
