import { ArrowLeft, ArrowRight, Plus, Trash2 } from "lucide-react";
import type { Segment } from "@/lib/types";
import { EDITOR } from "@/lib/strings";
import { cn } from "@/lib/utils";

const STATUS_DOT: Record<string, string> = {
  idle: "bg-fg-subtle/50",
  running: "bg-accent animate-pulse",
  done: "bg-success",
  error: "bg-danger",
};

export interface EditorRowProps {
  seg: Segment;
  onPatch: (patch: Partial<Segment>) => void;
  onTranslate: () => void;
  onReverse: () => void;
  onInsert: () => void;
  onDelete: () => void;
}

/** 一行 = 一段：左原文、右译文，行号 + 状态点 + 行级操作 */
export function EditorRow({
  seg,
  onPatch,
  onTranslate,
  onReverse,
  onInsert,
  onDelete,
}: EditorRowProps) {
  return (
    <div className="grid grid-cols-[52px_1fr_1fr_88px] border-b border-line/60 hover:bg-bg-hover/25">
      <div className="flex flex-col items-center gap-1 pt-2.5">
        <span className="font-mono text-micro text-fg-subtle">{seg.index + 1}</span>
        <span className={cn("size-1.5 rounded-full", STATUS_DOT[seg.status] ?? STATUS_DOT.idle)} />
      </div>

      <div className="border-l border-line/60 p-1.5">
        <textarea
          value={seg.src}
          spellCheck={false}
          onChange={(e) => onPatch({ src: e.target.value })}
          className="h-[calc(68px*var(--font-scale,1))] w-full resize-none rounded-control bg-transparent px-2 py-1.5 text-tiny leading-relaxed text-fg outline-none focus:bg-bg-base/60"
        />
      </div>

      <div className="border-l border-line/60 p-1.5">
        <textarea
          value={seg.dst}
          spellCheck={false}
          onChange={(e) => onPatch({ dst: e.target.value })}
          placeholder="—"
          className="h-[calc(68px*var(--font-scale,1))] w-full resize-none rounded-control bg-transparent px-2 py-1.5 text-tiny leading-relaxed text-fg outline-none placeholder:text-fg-subtle/60 focus:bg-bg-base/60"
        />
      </div>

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
