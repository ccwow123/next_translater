import type { Segment } from "./types";

/** FNV-1a 32 位指纹：只用来判断「译文还对不对得上原文」，不做安全用途 */
export function hashSrc(text: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i += 1) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return (h >>> 0).toString(16);
}

/**
 * 译文是否过期。编辑原文时由 `patchAt` 直接写 stale 标记，这里只读，
 * 避免每次渲染给所有段重算一遍指纹；老草稿没有标记时才回落到指纹比对。
 */
export function isStale(seg: Segment): boolean {
  if (typeof seg.stale === "boolean") return seg.stale;
  if (!seg.dst.trim() || !seg.src_hash) return false;
  return seg.src_hash !== hashSrc(seg.src);
}

/** 载入/恢复时补指纹：已有的译文视为与当前原文同步 */
export function stampSegments(list: Segment[]): Segment[] {
  return list.map((s) => ({
    ...s,
    src_hash: s.src_hash ?? hashSrc(s.src),
    stale: s.stale ?? false,
  }));
}

/** 改原文后是否还需要（重新）翻译：没译文，或译文过期 */
export function needsTranslate(seg: Segment): boolean {
  if (!seg.src.trim()) return false;
  return !seg.dst.trim() || isStale(seg);
}

/** 录入一段新译文后同步指纹与过期标记 */
export function withFreshDst(seg: Segment, dst: string): Segment {
  return { ...seg, dst, src_hash: hashSrc(seg.src), stale: false };
}
