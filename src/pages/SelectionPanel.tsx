import { AlertTriangle, Check, Copy, Loader2, Replace, X } from "lucide-react";
import { useEffect, useState } from "react";
import { onEvent } from "@/lib/events";
import { ipc } from "@/lib/ipc";
import { SELECTION } from "@/lib/strings";
import type {
  ClipboardTranslatedPayload,
  SelectionErrorPayload,
  SelectionLoadingPayload,
  SelectionResultPayload,
  SelectionSkippedPayload,
} from "@/lib/types";
import { cn } from "@/lib/utils";

type Phase = "idle" | "loading" | "done" | "error";

const SKIP_TEXT: Record<string, string> = {
  same_language: "与目标语言相同，无需翻译",
  too_long: "选中内容过长，已忽略",
  too_short: "选中内容过短，已忽略",
  self: "请先在其它程序里选中文字",
};

/**
 * 划词浮层。运行在独立 webview（label = "selection"）里，
 * 只订阅 selection:// 事件，不参与工作台的页面与配置加载。
 */
export function SelectionPanel() {
  const [phase, setPhase] = useState<Phase>("idle");
  const [src, setSrc] = useState("");
  const [dst, setDst] = useState("");
  const [message, setMessage] = useState("");
  const [copied, setCopied] = useState(false);
  /** 这句话能不能替换回源程序（后端按 caret 判定的结果） */
  const [replaceable, setReplaceable] = useState(false);
  /** 不能替换的原因 key："" / "disabled" / "not_editable" */
  const [replaceBlock, setReplaceBlock] = useState("");
  const [replacing, setReplacing] = useState(false);
  /** 替换失败的就地提示；文档内容没动 */
  const [replaceError, setReplaceError] = useState("");

  /** 新内容进来：上一句的替换状态一律作废 */
  const resetReplace = (canReplace = false, block = "") => {
    setReplaceable(canReplace);
    setReplaceBlock(block);
    setReplacing(false);
    setReplaceError("");
  };

  useEffect(() => {
    const offLoading = onEvent<SelectionLoadingPayload>("selection://loading", (p) => {
      setPhase("loading");
      setSrc(p.src);
      setDst("");
      setMessage("");
      setCopied(false);
      resetReplace();
    });
    const offResult = onEvent<SelectionResultPayload>("selection://result", (p) => {
      setPhase("done");
      setSrc(p.src);
      setDst(p.dst);
      setMessage("");
      setCopied(false);
      resetReplace(p.replaceable, p.replace_block);
    });
    const offError = onEvent<SelectionErrorPayload>("selection://error", (p) => {
      setPhase("error");
      setMessage(p.message);
      setCopied(false);
      resetReplace();
    });
    const offSkipped = onEvent<SelectionSkippedPayload>("selection://skipped", (p) => {
      setPhase("error");
      setMessage(SKIP_TEXT[p.reason] ?? "本次划词已跳过");
      setCopied(false);
      resetReplace();
    });
    // 剪贴板翻译复用同一块浮层：后端翻完才 emit，所以这里直接进 done，不出现 loading
    const offClip = onEvent<ClipboardTranslatedPayload>("clipboard://translated", (p) => {
      setPhase("done");
      setSrc(p.src);
      setDst(p.dst);
      setMessage("");
      setCopied(false);
      resetReplace(p.replaceable, p.replace_block);
    });
    return () => {
      offLoading();
      offResult();
      offError();
      offSkipped();
      offClip();
    };
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") void ipc.selectionHide();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const copy = () => {
    if (!dst) return;
    void ipc
      .selectionCopy(dst)
      .then(() => setCopied(true))
      .catch((e) => console.error("[selection] 复制失败", e));
  };

  /**
   * 替换：把译文粘回源程序、覆盖刚才的选区。
   * 只由用户点击触发，绝不自动执行；失败时文档不动、原因就地显示。
   */
  const replace = () => {
    if (!dst || !replaceable || replacing) return;
    setReplacing(true);
    setReplaceError("");
    void ipc
      .popupReplace()
      .then(() => {
        // 状态栏提示由后端的 popup://replaced 负责，这里只管收起浮层
        void ipc.selectionHide();
      })
      .catch((e) => {
        setReplacing(false);
        setReplaceError(String(e ?? "替换失败"));
        // 后端取走即作废：这一句不能再替换，按钮随之置灰
        setReplaceable(false);
      });
  };

  const canReplace = phase === "done" && !!dst && replaceable && !replacing;
  /** 置灰时的悬停说明：失败原因 > 后端给的原因 > 兜底 */
  const replaceTitle = !replaceable || replaceError
    ? replaceError || SELECTION.replaceBlockReason(replaceBlock)
    : SELECTION.replaceHint;

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden rounded-[14px] border border-white/10 bg-[#151A21]/95 text-[#E6EAF0] shadow-2xl backdrop-blur">
      <header className="flex h-9 shrink-0 items-center gap-2 border-b border-white/[0.08] px-3">
        <span className="text-[11px] font-medium tracking-wide text-[#8B95A5]">
          划词翻译
        </span>
        <span className="ml-auto truncate text-[11px] text-[#8B95A5]">
          {SELECTION.privacy}
        </span>
        <button
          type="button"
          title={SELECTION.close}
          onClick={() => void ipc.selectionHide()}
          className="ml-1 inline-flex size-6 shrink-0 items-center justify-center rounded-md text-[#8B95A5] transition-colors duration-120 hover:bg-white/[0.08] hover:text-[#E6EAF0]"
        >
          <X className="size-3.5" />
        </button>
      </header>

      <div className="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto px-3 py-2.5">
        {phase === "loading" ? (
          <div className="flex items-center gap-2 text-[13px] text-[#8B95A5]">
            <Loader2 className="size-3.5 animate-spin" />
            {SELECTION.loading}
          </div>
        ) : phase === "error" ? (
          <div className="flex items-start gap-2 text-[13px] leading-relaxed text-[#F59E0B]">
            <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
            <span>{message || SELECTION.empty}</span>
          </div>
        ) : phase === "done" ? (
          <>
            <p className="whitespace-pre-wrap break-words text-[14px] leading-relaxed text-[#E6EAF0]">
              {dst}
            </p>
            {replaceError ? (
              <p className="flex items-start gap-1.5 text-[11px] leading-relaxed text-[#F59E0B]">
                <AlertTriangle className="mt-0.5 size-3 shrink-0" />
                <span>未替换：{replaceError}</span>
              </p>
            ) : null}
            <div className="mt-auto border-t border-white/[0.06] pt-1.5">
              <p className="line-clamp-3 whitespace-pre-wrap break-words text-[11px] leading-relaxed text-[#8B95A5]">
                {src}
              </p>
            </div>
          </>
        ) : (
          <p className="text-[13px] text-[#8B95A5]">{SELECTION.empty}</p>
        )}
      </div>

      <footer className="flex h-10 shrink-0 items-center gap-2 border-t border-white/[0.08] px-3">
        <button
          type="button"
          disabled={!dst}
          onClick={copy}
          className={cn(
            "inline-flex items-center gap-1.5 rounded-md border border-white/10 px-2.5 py-1 text-[12px] transition-colors duration-120",
            "hover:bg-white/[0.08] disabled:cursor-not-allowed disabled:opacity-40",
            copied ? "text-[#22C55E]" : "text-[#E6EAF0]",
          )}
        >
          {copied ? <Check className="size-3.5" /> : <Copy className="size-3.5" />}
          {copied ? SELECTION.copied : SELECTION.copy}
        </button>

        {/* 置灰的按钮拿不到鼠标事件，悬停说明挂在外层 span 上才显示得出来 */}
        <span title={replaceTitle} className="inline-flex">
          <button
            type="button"
            disabled={!canReplace}
            onClick={replace}
            title={replaceTitle}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-md border border-white/10 px-2.5 py-1 text-[12px] transition-colors duration-120",
              "hover:bg-white/[0.08] disabled:cursor-not-allowed disabled:opacity-40",
              replacing ? "text-[#8B95A5]" : "text-[#E6EAF0]",
            )}
          >
            {replacing ? (
              <Loader2 className="size-3.5 animate-spin" />
            ) : (
              <Replace className="size-3.5" />
            )}
            {replacing ? SELECTION.replacing : SELECTION.replace}
          </button>
        </span>

        <span className="ml-auto text-[10px] text-[#8B95A5]">点击浮层外关闭</span>
      </footer>
    </div>
  );
}
