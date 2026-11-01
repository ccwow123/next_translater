import { useEffect } from "react";
import { toast } from "@/components/ui/Toast";
import { onEvent } from "@/lib/events";
import { CLIP } from "@/lib/strings";
import type {
  ClipboardErrorPayload,
  ClipboardSkippedPayload,
  ClipboardTextPayload,
  ClipboardTranslatedPayload,
} from "@/lib/types";
import { useClipboard } from "@/store/clipboard";
import { useConfig } from "@/store/config";
import { useUi } from "@/store/ui";

/**
 * App 级剪贴板事件桥。
 *
 * 挂在 `App.tsx` 而不是翻译页：页面是 `key={page}` 强制重挂载的，
 * 切到批量/设置时结果必须照常落进 store，切回来还能看到。
 */
export function ClipboardBridge() {
  const watch = useConfig((s) => s.config.clipboard.watch);
  const auto = useConfig((s) => s.config.clipboard.auto_translate);
  const setStatus = useUi((s) => s.setStatus);

  useEffect(() => {
    if (!watch) return;
    const clip = useClipboard.getState;
    // 失败只弹一次 toast：没配密钥时每复制一次弹一次会把界面刷满
    let failedOnce = false;

    const offs = [
      onEvent<ClipboardTextPayload>("clipboard://text", (p) => {
        clip().onText(p.text, auto);
        setStatus(CLIP.read(p.chars), "ok");
      }),
      onEvent<ClipboardTranslatedPayload>("clipboard://translated", (p) => {
        clip().onTranslated(p.dst);
        failedOnce = false;
        setStatus(CLIP.translated(p.dst.length), "ok");
      }),
      onEvent<ClipboardErrorPayload>("clipboard://error", (p) => {
        clip().onError(p.message);
        setStatus(p.message, "error");
        if (failedOnce) {
          console.warn("[clipboard] 自动翻译再次失败：", p.message);
          return;
        }
        failedOnce = true;
        toast.error(p.message);
      }),
      onEvent<ClipboardSkippedPayload>("clipboard://skipped", (p) => {
        clip().onSkipped(p.reason);
        if (p.reason === "too_long") {
          setStatus(CLIP.tooLong(p.chars), "error");
        } else if (p.reason === "same_language") {
          setStatus(CLIP.sameLanguage(p.detail), "idle");
        } else {
          setStatus(CLIP.busy, "idle");
        }
      }),
    ];

    return () => offs.forEach((off) => off());
  }, [watch, auto, setStatus]);

  return null;
}
