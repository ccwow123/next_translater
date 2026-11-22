"""SRT 字幕翻译示例：验证「格式一个字节都没变」。

为什么拿 SRT 当第一个靶子：
- 结构极简（序号 / 时间轴 / 文字行），肉眼就能看出格式有没有被破坏。
- 序号和时间轴必须逐字节不变，是可硬断言的。
- 字幕是最典型的「外部程序自己切、自己拼」场景。

跑法（在仓库根目录）：
    python tools/srt_demo.py

纯内存 demo：样本内嵌、结果打印到 stdout，不做任何文件读写。
要在真实文件上用同一套逻辑，把 `translate_srt()` 的入参换成文件内容、
返回值写回文件即可（切分与拼回的写法不用改）。
"""

from __future__ import annotations

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bridge_client import Bridge, list_backends  # noqa: E402

EXE = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "src-tauri", "target", "debug", "next-translater.exe",
)


def pick_backend(preferred: str = "") -> str:
    """选一个可用的 LLM 后端：优先用户指定的，否则取第一个 ready 的 custom: 平台。

    选 custom: 而不是百度，是因为 LLM 后端不按调用计费、并发不受限，
    更适合演示段落级乱序回包。
    """
    backends = list_backends(EXE)
    ready = [b for b in backends if b["ready"]]
    if not ready:
        raise SystemExit("配置里没有可用的后端，请先在应用设置里填密钥")

    if preferred:
        for b in ready:
            if b["id"] == preferred:
                return preferred
        print(f"指定的后端 {preferred} 不可用，自动改选", file=sys.stderr)

    for b in ready:
        if b["id"].startswith("custom:"):
            return b["id"]
    return ready[0]["id"]

# 故意用 CRLF，验证行尾风格还原
SAMPLE = "\r\n".join([
    "1",
    "00:00:01,000 --> 00:00:03,500",
    "The quick brown fox jumps over the lazy dog.",
    "",
    "2",
    "00:00:04,000 --> 00:00:06,200",
    "It is a fine day, isn't it?",
    "",
    "3",
    "00:00:07,000 --> 00:00:09,000",
    "Markdown in subtitles: **bold** and `code` stay put.",
    "",
])


def parse_srt(text: str) -> list[dict]:
    """切成块，保留每块的原始时间轴与序号。空行只是分隔，不参与翻译。"""
    blocks: list[dict] = []
    for chunk in text.replace("\r\n", "\n").split("\n\n"):
        lines = chunk.split("\n")
        if len(lines) < 2 or not lines[0].strip():
            continue
        blocks.append({
            "seq": lines[0],
            "timeline": lines[1],
            "text": "\n".join(lines[2:]),
        })
    return blocks


def rebuild_srt(blocks: list[dict], texts: dict[int, str], errors: dict[int, str]) -> str:
    """序号与时间轴原样写回，只替换文字行。失败的段落保留原文并在 stderr 提示。"""
    out: list[str] = []
    for i, b in enumerate(blocks):
        body = texts.get(i, b["text"])
        if i in errors:
            print(f"  [失败] 第 {i + 1} 段: {errors[i]}", file=sys.stderr)
        out.append(f'{b["seq"]}\n{b["timeline"]}\n{body}')
    return "\n\n".join(out) + "\n"


def skeleton(blocks: list[dict]) -> list[str]:
    """格式骨架：序号 + 时间轴。翻译前后必须逐字节相等。"""
    return [f'{b["seq"]}|{b["timeline"]}' for b in blocks]


def translate_srt(raw: str, backend: str = "") -> tuple[str, dict]:
    """输入 SRT 原文，返回 (译文, 统计)。不碰文件，纯字符串进出。"""
    had_crlf = "\r\n" in raw
    had_bom = raw.startswith("\ufeff")

    blocks = parse_srt(raw)
    if not blocks:
        raise SystemExit("没有解析到任何字幕块")

    backend = pick_backend(backend)

    with Bridge(EXE, backend=backend, src="英文", dst="中文") as b:
        info = b.info
        for i, blk in enumerate(blocks):
            # 段落级：一次发整段字幕文字（含多行），不做句级拆分
            b.submit(i, blk["text"])
        texts, errors = b.wait_all()

    out = rebuild_srt(blocks, texts, errors)

    # 硬断言：骨架逐字节不变。这是「格式没被破坏」的机器可验证判据。
    if skeleton(parse_srt(out)) != skeleton(blocks):
        raise AssertionError("格式骨架被破坏！")

    # 行尾风格还原：原文是 CRLF 就写回 CRLF
    if had_crlf:
        out = out.replace("\n", "\r\n")
    out = ("\ufeff" if had_bom else "") + out

    stats = {
        "blocks": len(blocks),
        "translated": len(texts),
        "failed": len(errors),
        "crlf": had_crlf,
        "bom": had_bom,
        "backend": info.get("backend"),
        "parallel": info.get("parallel"),
    }
    return out, stats


def main() -> None:
    out, stats = translate_srt(SAMPLE)
    print(f"后端: {stats['backend']} 并发: {stats['parallel']}")
    print(f"段落 {stats['blocks']} / 成功 {stats['translated']} / 失败 {stats['failed']}")
    print(f"源文本 CRLF={stats['crlf']} BOM={stats['bom']}")
    print("[OK] 骨架逐字节一致（序号 + 时间轴）")
    print("[OK] 行尾风格已还原" if stats["crlf"] else "[OK] 行尾为 LF")
    print("\n--- 译文 ---")
    # 打印时把 CRLF 显式标出来，方便肉眼确认（只用 ASCII，避开 Windows 控制台 GBK 代码页）
    print(out.replace("\r\n", "<CRLF>\n"))


if __name__ == "__main__":
    main()
