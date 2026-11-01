//! 各家签名算法。移植自旧版 `backends/*.py`，期望值由旧实现生成的固定向量锁定。

use base64::Engine as _;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

const HOST: &str = "tmt.tencentcloudapi.com";
const ACTION: &str = "TextTranslate";

pub fn md5_hex(s: &str) -> String {
    use md5::Md5;
    let mut h = Md5::new();
    h.update(s.as_bytes());
    h.finalize().iter().fold(String::new(), |mut acc, b| {
        let _ = write!(acc, "{b:02x}");
        acc
    })
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().fold(String::new(), |mut acc, b| {
        let _ = write!(acc, "{b:02x}");
        acc
    })
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC 密钥长度任意");
    mac.update(msg);
    mac.finalize().into_bytes().to_vec()
}

fn hmac_sha1(key: &[u8], msg: &[u8]) -> Vec<u8> {
    use sha1::Sha1;
    let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(key).expect("HMAC 密钥长度任意");
    mac.update(msg);
    mac.finalize().into_bytes().to_vec()
}

/// 腾讯云 TC3-HMAC-SHA256，返回完整 Authorization 头
pub fn tc3_authorization(
    secret_id: &str,
    secret_key: &str,
    timestamp: &str,
    date: &str,
    body: &[u8],
) -> String {
    let canonical_headers = format!(
        "content-type:application/json; charset=utf-8\nhost:{HOST}\nx-tc-action:{}\n",
        ACTION.to_lowercase()
    );
    let signed_headers = "content-type;host;x-tc-action";
    let hashed_payload = sha256_hex(body);
    let canonical_request = format!("POST\n/\n\n{canonical_headers}\n{signed_headers}\n{hashed_payload}");
    let credential_scope = format!("{date}/tmt/tc3_request");
    let hashed_canonical = sha256_hex(canonical_request.as_bytes());
    let string_to_sign = format!(
        "TC3-HMAC-SHA256\n{timestamp}\n{credential_scope}\n{hashed_canonical}"
    );

    let secret_date = hmac_sha256(format!("TC3{secret_key}").as_bytes(), date.as_bytes());
    let secret_service = hmac_sha256(&secret_date, b"tmt");
    let secret_signing = hmac_sha256(&secret_service, b"tc3_request");
    let signature = hmac_sha256(&secret_signing, string_to_sign.as_bytes())
        .iter()
        .fold(String::new(), |mut acc, b| {
            let _ = write!(acc, "{b:02x}");
            acc
        });

    format!(
        "TC3-HMAC-SHA256 Credential={secret_id}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}"
    )
}

/// 阿里云 RPC 专用百分号编码：仅保留 A-Za-z0-9-._~，其余大写十六进制
pub fn pct_encode(s: &str) -> String {
    use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
    const RPC: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'.')
        .remove(b'_')
        .remove(b'~');
    utf8_percent_encode(s, RPC).to_string()
}

/// 阿里云 RPC 签名，返回 (canonical_query, string_to_sign, signature)
pub fn aliyun_sign(secret: &str, params: &[(String, String)]) -> (String, String, String) {
    let mut sorted: Vec<&(String, String)> = params.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));

    let canon = sorted
        .iter()
        .map(|(k, v)| format!("{}={}", pct_encode(k), pct_encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let string_to_sign = format!("POST&%2F&{}", pct_encode(&canon));
    let digest = hmac_sha1(secret.as_bytes(), string_to_sign.as_bytes());
    let signature = base64::engine::general_purpose::STANDARD.encode(digest);
    (canon, string_to_sign, signature)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_matches_known_vector() {
        assert_eq!(md5_hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn percent_encoding_matches_python() {
        // 期望值由旧版 _pct_encode 生成
        assert_eq!(pct_encode("a b"), "a%20b");
        assert_eq!(pct_encode("a/b"), "a%2Fb");
        assert_eq!(pct_encode("a~b"), "a~b");
        assert_eq!(pct_encode("a*b"), "a%2Ab");
        assert_eq!(pct_encode("a+b"), "a%2Bb");
        assert_eq!(pct_encode("中文"), "%E4%B8%AD%E6%96%87");
        assert_eq!(pct_encode("a=b&c"), "a%3Db%26c");
    }

    /// 固定向量：body / 密钥 / 时间戳全部写死，期望值来自旧版 Python 实现
    #[test]
    fn tc3_authorization_matches_python() {
        let body = br#"{"SourceText":"hello","Source":"en","Target":"zh","ProjectId":0}"#;
        assert_eq!(
            sha256_hex(body),
            "831da3d0b11f9c2c6faec528c7e863acee7bbe9c4e43a97f5c086b3538cf5ccb"
        );
        let auth = tc3_authorization("AKIDTEST", "SECRETKEY", "1700000000", "2023-11-14", body);
        assert_eq!(
            auth,
            "TC3-HMAC-SHA256 Credential=AKIDTEST/2023-11-14/tmt/tc3_request, \
             SignedHeaders=content-type;host;x-tc-action, \
             Signature=ce404e5375e4a0c7bd8ecfe0533dd5767699f13b824afd9e8219c3443846ab91"
        );
    }

    #[test]
    fn aliyun_signature_matches_python() {
        let params: Vec<(String, String)> = vec![
            ("Action".into(), "TranslateGeneral".into()),
            ("AccessKeyId".into(), "AKTEST".into()),
            ("Format".into(), "JSON".into()),
            ("SignatureMethod".into(), "HMAC-SHA1".into()),
            (
                "SignatureNonce".into(),
                "00000000-0000-4000-8000-000000000000".into(),
            ),
            ("SignatureVersion".into(), "1.0".into()),
            ("Timestamp".into(), "2023-11-14T00:00:00Z".into()),
            ("Version".into(), "2018-10-12".into()),
            ("FormatType".into(), "text".into()),
            ("Scene".into(), "general".into()),
            ("SourceLanguage".into(), "en".into()),
            ("TargetLanguage".into(), "zh".into()),
            ("SourceText".into(), "hello world ~*()+ 中文".into()),
        ];
        let (canon, _sts, sig) = aliyun_sign("SECRET", &params);
        assert!(canon.contains("SourceText=hello%20world%20~%2A%28%29%2B%20%E4%B8%AD%E6%96%87"));
        assert!(canon.starts_with("AccessKeyId=AKTEST&Action=TranslateGeneral&Format=JSON"));
        assert_eq!(sig, "SWcz1B0gvuWr4w4rP3AT79aw65o=");
    }
}
