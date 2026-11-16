import { AlertTriangle, CheckCircle2, ClipboardCheck, ClipboardX, Loader2 } from "lucide-react";
import { useEffect } from "react";
import { onEvent } from "@/lib/events";
import { ipc } from "@/lib/ipc";
import { BACKEND, CLIP, SELECTION } from "@/lib/strings";
import type { BackendId, ClipboardPausedPayload } from "@/lib/types";
import { cn } from "@/lib/utils";
import { useClipboard } from "@/store/clipboard";
import { useConfig } from "@/store/config";
import { useUi } from "@/store/ui";

/** 把后端 id（含 custom:xxx）转成人话 */
export function backendLabel(id: BackendId | string): string {
  if (id.startsWith("custom:")) return BACKEND.customPrefix + id.slice(7);
  const table = BACKEND as Record<string, string>;
  return table[id] ?? id;
}

export function StatusBar() {
  const backend = useConfig((s) => s.config.backend);
  const dirty = useConfig((s) => s.dirty);
  const watch = useConfig((s) => s.config.clipboard.watch);
  const paused = useClipboard((s) => s.paused);
  const setPaused = useClipboard((s) => s.setPaused);
  const { message, tone, progress, setStatus } = useUi();

  // 监控被关掉时把会话级暂停一起复位，否则下次打开监控会莫名其妙「不工作」
  useEffect(() => {
    if (watch || !paused) return;
    setPaused(false);
    void ipc.clipboardSetPaused(false).catch(() => undefined);
  }, [watch, paused, setPaused]);

  // 托盘菜单也能切暂停，它不经过前端命令，靠事件把状态栏拉回来
  useEffect(() => {
    return onEvent<ClipboardPausedPayload>("clipboard://paused", (p) => {
      setPaused(p.paused);
      setStatus(p.paused ? CLIP.pausedStatus : CLIP.resumedStatus, p.paused ? "idle" : "ok");
    });
  }, [setPaused, setStatus]);

  // 浮层「替换」成功后主窗口留痕：浮层与主窗口是两个 webview，
  // 浮层当场就收起了，结果只能靠后端事件带过来
  useEffect(() => {
    return onEvent<null>("popup://replaced", () => setStatus(SELECTION.replaced, "ok"));
  }, [setStatus]);

  const toggleWatch = () => {
    const next = !paused;
    setPaused(next);
    void ipc
      .clipboardSetPaused(next)
      .catch((e) => console.error("[clipboard] 暂停切换失败", e));
    setStatus(next ? CLIP.pausedStatus : CLIP.resumedStatus, next ? "idle" : "ok");
  };

  const pct =
    progress && progress.total > 0
      ? Math.min(100, Math.round((progress.done / progress.total) * 100))
      : null;

  return (
    <footer className="fixed inset-x-0 bottom-0 z-30 flex h-7 items-center gap-3 border-t border-line bg-bg-surface pl-[calc(84px+12px)] pr-3 text-tiny">
      <span className="flex items-center gap-1.5 text-fg-muted">
        <span className="size-1.5 rounded-full bg-accent" />
        {backendLabel(backend)}
      </span>

      <span className="h-3 w-px bg-line" />

      <span
        className={cn(
          "flex min-w-0 flex-1 items-center gap-1.5 truncate",
          tone === "error" && "text-danger",
          tone === "ok" && "text-success",
          tone === "busy" && "text-fg-muted",
          tone === "idle" && "text-fg-subtle",
        )}
      >
        {tone === "busy" ? <Loader2 className="size-3 shrink-0 animate-spin" /> : null}
        {tone === "ok" ? <CheckCircle2 className="size-3 shrink-0" /> : null}
        {tone === "error" ? <AlertTriangle className="size-3 shrink-0" /> : null}
        <span className="truncate">{message}</span>
      </span>

      {watch ? (
        <>
          <span className="h-3 w-px bg-line" />
          <button
            type="button"
            onClick={toggleWatch}
            aria-pressed={paused}
            title={paused ? CLIP.paused : CLIP.watching}
            className={cn(
              "flex shrink-0 items-center gap-1 transition-colors duration-120",
              paused ? "text-fg-subtle hover:text-fg" : "text-accent hover:text-fg",
            )}
          >
            {paused ? (
              <ClipboardX className="size-3" strokeWidth={2} />
            ) : (
              <ClipboardCheck className="size-3" strokeWidth={2} />
            )}
            <span className="text-micro">{paused ? CLIP.badgePaused : CLIP.badgeWatching}</span>
          </button>
        </>
      ) : null}

      {dirty ? <span className="shrink-0 text-fg-subtle">配置未保存</span> : null}

      {pct !== null ? (
        <span className="flex shrink-0 items-center gap-2">
          <span className="h-1 w-24 overflow-hidden rounded-full bg-bg-elevated">
            <span
              className="block h-full rounded-full bg-accent transition-[width] duration-200"
              style={{ width: `${pct}%` }}
            />
          </span>
          <span className="font-mono text-micro text-fg-subtle">
            {progress!.done}/{progress!.total}
          </span>
        </span>
      ) : null}
    </footer>
  );
}
