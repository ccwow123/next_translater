# -*- coding: utf-8 -*-
"""用旧版 Python DPAPI 实现解密旧配置里的密钥，输出指纹（md5/长度/尾4位），
与 Rust 端 examples/key_probe.rs 的输出逐项比对，确认跨语言解密一致。
"""

import hashlib
import json
import os
import sys

OLD = r"E:\Files\translater\modular"
sys.path.insert(0, OLD)

from src.utils import secure  # noqa: E402

CFG = os.path.join(os.path.expanduser("~"), ".translate_gui_config.json")


def fp(name, value):
    if not value:
        print("  %-28s <空>" % name)
        return
    print("  %-28s len=%-4d md5=%s tail=%s" %
          (name, len(value), hashlib.md5(value.encode("utf-8")).hexdigest()[:12],
           value[-4:]))


def main():
    with open(CFG, encoding="utf-8") as f:
        cfg = json.load(f)

    print("旧配置:", CFG)
    for section, field in [
        ("baidu", "appkey_enc"),
        ("siliconflow", "api_key_enc"),
        ("tencent", "secret_key_enc"),
        ("alicloud", "access_key_secret_enc"),
        ("caiyun", "token_enc"),
    ]:
        raw = (cfg.get(section) or {}).get(field) or ""
        fp(section, secure.decrypt_text(raw) if raw else "")

    for i, p in enumerate(cfg.get("custom_platforms") or []):
        raw = p.get("api_key_enc") or ""
        fp("custom[%d].%s" % (i, p.get("name")), secure.decrypt_text(raw) if raw else "")


if __name__ == "__main__":
    main()
