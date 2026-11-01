import { ArrowLeft, ArrowRight, Plus, Trash2 } from "lucide-react";
import { useMemo } from "react";
import { diffWords } from "@/lib/diff";
import { EDITOR } from "@/lib/strings";
import type { Segment } from "@/lib/types";
import { cn } from "@/lib/utils";

const STATUS_DOT: Record<string, string> = {
  idle: "bg-fg-subtle/50",
  running: "bg-accent animate-pulse",
  done: "bg-success",
  error: "bg-danger",
};

/** 三个内容列（原文 / 译文 / 回译）共用的高度，跟着界面字号缩放 */
const CELL_H = "h-[calc(68px*var(--font-scale,1))]";

export interface EditorRowProps {
  seg: Segment;
  /** 原文改过、译文还在：译文可能过期 */
  stale: boolean;
  /** 是否显示回译列 */
  showBack: boolean;
  /** 查找命中且为当前命中行：整行描一圈强调边 */
  highlight?: boolean;
  onPatch: (patch: Partial<Segment>) => void;
  onTranslate: () => void;
  onReverse: () => void;
  onInsert: () => void;
  onDelete: () => void;
}

/** 一行 = 一段：左原文、中译文、右回译（可选），行号 + 状态点 + 行级操作 */
export function EditorRow({
  seg,
  stale,
  showBack,
  highlight = false,
  onPatch,
  onTranslate,
  onReverse,
  onInsert,
  onDelete,
}: EditorRowProps) {
  const back = seg.back ?? "";
  const parts = useMemo(
    () => (showBack && back ? diffWords(seg.src, back) : []),
    [showBack, back, seg.src],
  );

  return (
    <div
      className={cn(
        "grid border-b border-line/60 hover:bg-bg-hover/25",
        showBack ? "grid-cols-[52px_1fr_1fr_1fr_88px]" : "grid-cols-[52px_1fr_1fr_88px]",
        highlight && "bg-accent/8 ring-1 ring-inset ring-accent/45",
      )}
    >
      <div className="flex flex-col items-center gap-1 pt-2.5">
        <span className="font-mono text-micro text-fg-subtle">{seg.index + 1}</span>
        <span
          title={stale ? EDITOR.staleHint : undefined}
          className={cn(
            "size-1.5 rounded-full",
            stale ? "bg-warn ring-2 ring-warn/25" : (STATUS_DOT[seg.status] ?? STATUS_DOT.idle),
          )}
        />
      </div>

      <div className="border-l border-line/60 p-1.5">
        <textarea
          value={seg.src}
          spellCheck={false}
          onChange={(e) => onPatch({ src: e.target.value })}
          className={cn(
            CELL_H,
            "w-full resize-none rounded-control bg-transparent px-2 py-1.5 text-tiny leading-relaxed text-fg outline-none focus:bg-bg-base/60",
          )}
        />
      </div>

      <div className="border-l border-line/60 p-1.5">
        <textarea
          value={seg.dst}
          spellCheck={false}
          onChange={(e) => onPatch({ dst: e.target.value })}
          placeholder="—"
          className={cn(
            CELL_H,
            "w-full resize-none rounded-control bg-transparent px-2 py-1.5 text-tiny leading-relaxed text-fg outline-none placeholder:text-fg-subtle/60 focus:bg-bg-base/60",
          )}
        />
      </div>

      {showBack ? (
        <div className="border-l border-line/60 p-1.5">
          {back ? (
            <div
              title={back}
              className={cn(
                CELL_H,
                "overflow-auto whitespace-pre-wrap rounded-control bg-warn/6 px-2 py-1.5 text-tiny leading-relaxed text-fg-muted",
              )}
            >
              {parts.map((p, i) =>
                p.changed ? (
                  <mark
                    key={i}
                    className="rounded-sm bg-warn/30 text-fg"
                    title={EDITOR.backDiffHint}
                  >
                    {p.text}
                  </mark>
                ) : (
                  <span key={i}>{p.text}</span>
                ),
              )}
            </div>
          ) : (
            <div
              className={cn(
                CELL_H,
                "rounded-control px-2 py-1.5 text-tiny leading-relaxed text-fg-subtle/50",
              )}
            >
              —
            </div>
          )}
        </div>
      ) : null}

      <div className="flex items-start justify-center gap-0.5 pt-2">
        <button
          type="button"
          onClick={onTranslate}
          title={EDITOR.translateOne}
          className="rounded p-1 text-fg-subtle transition-colors duration-120 hover:bg-accent/12 hover:text-accent"
        >
          <ArrowRight className="size-3.5" />
        </button>
        <button
          type="button"
          onClick={onReverse}
          title={EDITOR.reverseOne}
          className="rounded p-1 text-fg-subtle transition-colors duration-120 hover:bg-accent/12 hover:text-accent"
        >
          <ArrowLeft className="size-3.5" />
        </button>
        <button
          type="button"
          onClick={onInsert}
          title={EDITOR.insertBelow}
          className="rounded p-1 text-fg-subtle transition-colors duration-120 hover:bg-bg-elevated hover:text-fg"
        >
          <Plus className="size-3.5" />
        </button>
        <button
          type="button"
          onClick={onDelete}
          title={EDITOR.deleteRow}
          className="rounded p-1 text-fg-subtle transition-colors duration-120 hover:bg-danger/12 hover:text-danger"
        >
          <Trash2 className="size-3.5" />
        </button>
      </div>
    </div>
  );
}
