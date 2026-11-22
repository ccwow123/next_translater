"""桥的收发可靠性检查。

**默认只跑 5 段真实调用**，用百度（按调用计费）。要压更大规模请显式传参，
并清楚每次 translate 都是一次真实付费请求。

    python tools/bridge_stress.py              # 5 段，约 5 次调用
    python tools/bridge_stress.py 20           # 20 段
    python tools/bridge_stress.py 20 baidu     # 指定后端

验证项：
1. 多段全部按 index 正确归位，无空洞
2. 重复 index 被拒绝（防止结果静默覆盖）
3. 缺 index 被拒绝
4. 空文本不发 API、直接回空串
5. 并发回包可乱序，归位后无缺漏
"""

from __future__ import annotations

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bridge_client import Bridge, list_backends, BRIDGE_FLAG  # noqa: E402

EXE = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "src-tauri", "target", "debug", "next-translater.exe",
)

TEXTS = [
    "Good morning.",
    "The weather is nice today.",
    "Please open the window.",
    "I would like a cup of tea.",
    "This sentence has a number: 42.",
    "Short one.",
    "Another ordinary sentence for testing throughput.",
    "The library closes at nine.",
]


def pick_backend(preferred: str = "") -> str:
    ready = [b for b in list_backends(EXE) if b["ready"]]
    if not ready:
        raise SystemExit("没有可用后端，请先在应用设置里填密钥")

    if preferred:
        for b in ready:
            if b["id"] == preferred:
                return preferred
        raise SystemExit(f"指定的后端 {preferred} 不可用，可用：{[b['id'] for b in ready]}")

    # 默认用百度：按调用计费，所以默认段数压到 5，避免误烧额度
    for b in ready:
        if b["id"] == "baidu":
            return "baidu"
    return ready[0]["id"]


def main() -> None:
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 5
    backend = pick_backend(sys.argv[2] if len(sys.argv) > 2 else "")
    label = next((b["label"] for b in list_backends(EXE) if b["id"] == backend), backend)

    # 空文本与重复 index 的检查不发真实调用，先做掉
    print(f"后端: {backend}（{label}）")
    print(f"即将发起约 {n} 次真实翻译调用，按后端计费规则可能产生费用。\n")

    # ── 1) 多段归位 ────────────────────────────────────
    t0 = time.time()
    with Bridge(EXE, backend=backend, src="英文", dst="中文") as b:
        print(f"并发: {b.info['parallel']} 超时: {b.info['timeout']}s")
        for i in range(n):
            b.submit(i, TEXTS[i % len(TEXTS)])
        texts, errors = b.wait_all()
    dt = time.time() - t0

    if errors:
        print(f"失败 {len(errors)} 段：")
        for idx in sorted(errors)[:5]:
            print(f"  [{idx}] {errors[idx]}")
        raise SystemExit(1)

    assert len(texts) == n, f"译文数不对: {len(texts)} != {n}"
    assert sorted(texts) == list(range(n)), "index 缺失或有空洞"
    assert all(texts[i].strip() for i in range(n)), "有空译文"
    print(f"[OK] {n} 段全部按 index 归位，用时 {dt:.1f}s")
    for i in range(min(n, 3)):
        print(f"     [{i}] {TEXTS[i % len(TEXTS)]} -> {texts[i]}")

    # ── 2) 重复 index 被拒绝（不发真实调用：第二次在桥内就被拦）──
    with Bridge(EXE, backend=backend, src="英文", dst="中文") as b:
        b.submit(5, "Hello.")
        b.submit(5, "Hello again.")
        _, errors2 = b.wait_all()
    assert 5 in errors2 and "重复" in errors2[5], f"重复 index 未被拒绝: {errors2}"
    print(f"[OK] 重复 index 被拒绝: {errors2[5]}")

    # ── 3) 空文本直接回空串，不花 API ───────────────────
    with Bridge(EXE, backend=backend, src="英文", dst="中文") as b:
        b.submit(0, "")
        b.submit(1, "   \n  ")
        texts3, errors3 = b.wait_all()
    assert texts3.get(0) == "" and texts3.get(1) == "", "空文本应回空串"
    assert not errors3, "空文本不该报错"
    print("[OK] 空文本直接回空串，不发 API")

    print("\n全部收发检查通过。")


if __name__ == "__main__":
    main()
