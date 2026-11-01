# -*- coding: utf-8 -*-
"""用旧版 Python 实现生成黄金向量，供 Rust 移植后逐字节比对。

产出：
  1. src-tauri/tests/fixtures/preserve/*.golden.json   —— 分块/合并/计数
  2. 控制台打印 —— 腾讯 TC3 签名、阿里云 RPC 签名的固定期望值
"""

import base64
import hashlib
import hmac
import json
import os
import sys
import urllib.parse

OLD = r"E:\Files\translater\modular"
sys.path.insert(0, OLD)

from src.core.preserve import split_blocks, merge_paragraphs, segment_counts  # noqa: E402

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIX = os.path.join(HERE, "src-tauri", "tests", "fixtures", "preserve")


def normalize_blocks(blocks):
    """统一成 {"kind": str, "parts": [str, ...]}，Rust 侧用同样的形状比对"""
    out = []
    for btype, content in blocks:
        if isinstance(content, tuple):
            out.append({"kind": btype, "parts": [content[0], content[1]]})
        elif content == "":
            out.append({"kind": btype, "parts": []})
        else:
            out.append({"kind": btype, "parts": [content]})
    return out


def gen_preserve():
    files = [f for f in os.listdir(FIX) if not f.endswith(".golden.json")]
    for name in sorted(files):
        path = os.path.join(FIX, name)
        with open(path, encoding="utf-8") as f:
            text = f.read()
        blocks = split_blocks(text)
        merged = merge_paragraphs(blocks)
        n, _ = segment_counts(text, text)
        payload = {
            "source": name,
            "blocks": normalize_blocks(blocks),
            "merged": normalize_blocks(merged),
            "count": n,
        }
        out = path + ".golden.json"
        with open(out, "w", encoding="utf-8", newline="\n") as f:
            json.dump(payload, f, ensure_ascii=False, indent=1)
        print("  %-12s blocks=%-3d merged=%-3d count=%d" %
              (name, len(blocks), len(merged), n))


# ── 腾讯云 TC3-HMAC-SHA256 ─────────────────────────────────


def _hmac_sha256(key, msg):
    return hmac.new(key, msg.encode("utf-8"), hashlib.sha256).digest()


def tc3(secret_id, secret_key, timestamp, date, body_bytes):
    host = "tmt.tencentcloudapi.com"
    action = "TextTranslate"
    canonical_headers = ("content-type:application/json; charset=utf-8\n"
                         "host:%s\nx-tc-action:%s\n" % (host, action.lower()))
    signed_headers = "content-type;host;x-tc-action"
    hashed_payload = hashlib.sha256(body_bytes).hexdigest()
    canonical_request = "POST\n/\n\n%s\n%s\n%s" % (
        canonical_headers, signed_headers, hashed_payload)
    credential_scope = "%s/tmt/tc3_request" % date
    hashed_canonical = hashlib.sha256(
        canonical_request.encode("utf-8")).hexdigest()
    string_to_sign = "TC3-HMAC-SHA256\n%s\n%s\n%s" % (
        timestamp, credential_scope, hashed_canonical)
    secret_date = _hmac_sha256(("TC3" + secret_key).encode("utf-8"), date)
    secret_service = _hmac_sha256(secret_date, "tmt")
    secret_signing = _hmac_sha256(secret_service, "tc3_request")
    signature = hmac.new(secret_signing, string_to_sign.encode("utf-8"),
                         hashlib.sha256).hexdigest()
    auth = ("TC3-HMAC-SHA256 Credential=%s/%s, SignedHeaders=%s, Signature=%s"
            % (secret_id, credential_scope, signed_headers, signature))
    return hashed_payload, hashed_canonical, string_to_sign, auth


# ── 阿里云 RPC HMAC-SHA1 ──────────────────────────────────


def pct(s):
    v = urllib.parse.quote(str(s), safe="")
    return v.replace("+", "%20").replace("*", "%2A").replace("%7E", "~")


def aliyun_sign(secret, params):
    items = sorted(params.items())
    canon = "&".join("%s=%s" % (pct(k), pct(v)) for k, v in items)
    sts = "POST&%2F&" + pct(canon)
    digest = hmac.new(secret.encode("utf-8"),
                      sts.encode("utf-8"), hashlib.sha1).digest()
    return canon, sts, base64.b64encode(digest).decode("utf-8")


def main():
    print("== preserve 黄金向量 ==")
    gen_preserve()

    print()
    print("== 腾讯 TC3 固定向量 ==")
    body = json.dumps(
        {"SourceText": "hello", "Source": "en", "Target": "zh", "ProjectId": 0},
        ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    hp, hc, sts, auth = tc3("AKIDTEST", "SECRETKEY",
                            "1700000000", "2023-11-14", body)
    print('  body        = %s' % body.decode())
    print('  hashed      = %s' % hp)
    print('  hashed_canon= %s' % hc)
    print('  sts         = %s' % sts.replace("\n", "\\n"))
    print('  auth        = %s' % auth)

    print()
    print("== 阿里云 RPC 固定向量 ==")
    params = {
        "Action": "TranslateGeneral",
        "AccessKeyId": "AKTEST",
        "Format": "JSON",
        "SignatureMethod": "HMAC-SHA1",
        "SignatureNonce": "00000000-0000-4000-8000-000000000000",
        "SignatureVersion": "1.0",
        "Timestamp": "2023-11-14T00:00:00Z",
        "Version": "2018-10-12",
        "FormatType": "text",
        "Scene": "general",
        "SourceLanguage": "en",
        "TargetLanguage": "zh",
        "SourceText": "hello world ~*()+ 中文",
    }
    canon, sts, sig = aliyun_sign("SECRET", params)
    print('  canon = %s' % canon)
    print('  sts   = %s' % sts)
    print('  sig   = %s' % sig)

    print()
    print("== 百分号编码边界 ==")
    for s in ["a b", "a/b", "a~b", "a*b", "a+b", "中文", "a=b&c"]:
        print("  %-8s -> %s" % (s, pct(s)))


if __name__ == "__main__":
    main()
