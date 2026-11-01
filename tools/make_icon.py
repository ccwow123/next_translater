# -*- coding: utf-8 -*-
"""生成应用图标：深色圆角底 + 蓝色/浅色双横条（语言对照的抽象标记）。

纯标准库实现（zlib + struct），不依赖 Pillow。
用法：python tools/make_icon.py
产出：src-tauri/icons/icon.ico、32x32.png、128x128.png、icon.png
"""

import os
import struct
import zlib

OUT_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "src-tauri", "icons")

SUPER = 4          # 超采样倍数
BASE = 256         # 基准渲染尺寸
SS = BASE * SUPER

BG = (20, 26, 34)
BORDER = (42, 52, 66)
ACCENT = (47, 111, 237)
LIGHT = (230, 234, 240)


def _rounded_rect(x, y, x0, y0, x1, y1, r):
    """点是否落在圆角矩形内（x,y 为像素中心归一化到基准尺寸）"""
    if x < x0 or x > x1 or y < y0 or y > y1:
        return False
    cx = min(max(x, x0 + r), x1 - r)
    cy = min(max(y, y0 + r), y1 - r)
    dx = x - cx
    dy = y - cy
    return dx * dx + dy * dy <= r * r


def _sample(x, y):
    """返回该点颜色（RGBA），坐标已归一化到 [0,1)"""
    s = 1.0
    # 整块圆角底
    if _rounded_rect(x, y, 0.06, 0.06, 0.94, 0.94, 0.20):
        r, g, b = BG
        # 1px 内描边
        if not _rounded_rect(x, y, 0.08, 0.08, 0.92, 0.92, 0.19):
            r, g, b = BORDER
        # 上横条（强调色）
        if _rounded_rect(x, y, 0.24, 0.30, 0.76, 0.435, 0.055):
            r, g, b = ACCENT
        # 下横条（浅色）
        if _rounded_rect(x, y, 0.24, 0.565, 0.62, 0.70, 0.055):
            r, g, b = LIGHT
        # 右侧小方块，呼应"另一语言"
        if _rounded_rect(x, y, 0.68, 0.565, 0.76, 0.70, 0.045):
            r, g, b = ACCENT
        return (r, g, b, 255)
    return (0, 0, 0, 0)


def render_base():
    """渲染 BASE 尺寸的 RGBA 像素（超采样后盒式降采样）"""
    rows = []
    inv = 1.0 / SS
    for py in range(BASE):
        row = []
        for px in range(BASE):
            ar = ag = ab = aa = 0
            for sy in range(SUPER):
                for sx in range(SUPER):
                    x = (px * SUPER + sx + 0.5) * inv
                    y = (py * SUPER + sy + 0.5) * inv
                    r, g, b, a = _sample(x, y)
                    ar += r * a
                    ag += g * a
                    ab += b * a
                    aa += a
            if aa == 0:
                row.append((0, 0, 0, 0))
            else:
                n = SUPER * SUPER
                row.append((ar // aa, ag // aa, ab // aa, aa // n))
        rows.append(row)
    return rows


def downscale(rows, size):
    """从 BASE 图像盒式降采样到 size"""
    factor = BASE // size
    out = []
    for y in range(size):
        line = []
        for x in range(size):
            ar = ag = ab = aa = 0
            for dy in range(factor):
                for dx in range(factor):
                    r, g, b, a = rows[y * factor + dy][x * factor + dx]
                    ar += r * a
                    ag += g * a
                    ab += b * a
                    aa += a
            if aa == 0:
                line.append((0, 0, 0, 0))
            else:
                n = factor * factor
                line.append((ar // aa, ag // aa, ab // aa, aa // n))
        out.append(line)
    return out


def to_png(pixels):
    size = len(pixels)
    raw = bytearray()
    for row in pixels:
        raw.append(0)  # filter type 0
        for r, g, b, a in row:
            raw += bytes((r, g, b, a))

    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def build_ico(pngs):
    """pngs: [(size, png_bytes), ...] → ICO 容器（PNG 压缩条目）"""
    count = len(pngs)
    header = struct.pack("<HHH", 0, 1, count)
    entries = b""
    data = b""
    offset = 6 + 16 * count
    for size, png in pngs:
        dim = 0 if size >= 256 else size
        entries += struct.pack(
            "<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset + len(data)
        )
        data += png
    return header + entries + data


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    print("渲染基准图 %dx%d（超采样 %dx）…" % (BASE, BASE, SUPER))
    base = render_base()

    sizes = [256, 128, 64, 48, 32, 16]
    pngs = []
    for s in sizes:
        px = base if s == BASE else downscale(base, s)
        pngs.append((s, to_png(px)))
        print("  %dx%d ok" % (s, s))

    ico_path = os.path.join(OUT_DIR, "icon.ico")
    with open(ico_path, "wb") as f:
        f.write(build_ico(pngs))
    print("写出 %s (%d 字节)" % (ico_path, os.path.getsize(ico_path)))

    for name, size in (("32x32.png", 32), ("128x128.png", 128), ("icon.png", 256)):
        px = base if size == BASE else downscale(base, size)
        p = os.path.join(OUT_DIR, name)
        with open(p, "wb") as f:
            f.write(to_png(px))
        print("写出 %s" % p)


if __name__ == "__main__":
    main()
