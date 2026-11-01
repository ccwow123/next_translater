/**
 * 语言方向的轻量辅助。与 Rust 端 `text::lang` 的显示名保持一致。
 * 只做脚本级判断（假名 / 谚文 / 西里尔 / 汉字 / 拉丁），
 * 不区分同属拉丁字母的英、法、德文——这里只需要一个可用的目标语言。
 */

export const AUTO_LANG = "自动检测";

/** 从文本粗略推断语言；判不出时回退中文 */
export function guessLang(text: string): string {
  const sample = text.slice(0, 400);
  if (!sample.trim()) return "中文";

  let han = 0;
  let kana = 0;
  let hangul = 0;
  let cyrillic = 0;
  let latin = 0;

  for (const ch of sample) {
    const c = ch.codePointAt(0) ?? 0;
    if ((c >= 0x3040 && c <= 0x30ff) || (c >= 0x31f0 && c <= 0x31ff)) kana += 1;
    else if (c >= 0xac00 && c <= 0xd7af) hangul += 1;
    else if (c >= 0x0400 && c <= 0x04ff) cyrillic += 1;
    else if (c >= 0x4e00 && c <= 0x9fff) han += 1;
    else if ((c >= 0x41 && c <= 0x5a) || (c >= 0x61 && c <= 0x7a)) latin += 1;
  }

  if (kana > 0) return "日文";
  if (hangul > 0) return "韩文";
  if (cyrillic > han && cyrillic > latin) return "俄文";
  if (han > 0) return "中文";
  if (latin > 0) return "英文";
  return "中文";
}
