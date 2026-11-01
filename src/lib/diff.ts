/** 词级 diff：给回译结果做高亮，标出与原文不一致的片段 */

export interface DiffPart {
  text: string;
  changed: boolean;
}

/** 中日韩按单字切，拉丁按词切，空白与其它符号各自成段 */
const TOKEN_RE =
  /[\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]|[A-Za-z0-9]+(?:['’-][A-Za-z0-9]+)*|\s+|[^\s]/g;

/** 词数超过这个量级就不做 LCS，直接原样返回（避免长段落卡 UI） */
const MAX_CELLS = 250_000;

function tokenize(text: string): string[] {
  return text.match(TOKEN_RE) ?? [];
}

/** 返回 target 相对 base 的差异片段：changed=true 表示 back 里新增/改写的部分 */
export function diffWords(base: string, target: string): DiffPart[] {
  const a = tokenize(base);
  const b = tokenize(target);
  if (!a.length || !b.length || a.length * b.length > MAX_CELLS) {
    return [{ text: target, changed: false }];
  }

  const n = a.length;
  const m = b.length;
  // dp[i][j] = a[i..] 与 b[j..] 的最长公共子序列长度
  const dp: number[][] = Array.from({ length: n + 1 }, () => new Array<number>(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i -= 1) {
    for (let j = m - 1; j >= 0; j -= 1) {
      dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }

  const parts: DiffPart[] = [];
  const push = (text: string, changed: boolean) => {
    const last = parts[parts.length - 1];
    if (last && last.changed === changed) last.text += text;
    else parts.push({ text, changed });
  };

  let i = 0;
  let j = 0;
  while (j < m) {
    if (i < n && a[i] === b[j]) {
      push(b[j], false);
      i += 1;
      j += 1;
    } else if (i < n && dp[i + 1][j] >= dp[i][j + 1]) {
      i += 1;
    } else {
      push(b[j], true);
      j += 1;
    }
  }
  return parts;
}
