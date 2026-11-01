import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useRef } from "react";
import { isTauri } from "./events";

export interface FileDropOptions {
  /** 松开鼠标时拿到的路径（已过滤空值），一个或多个 */
  onPaths: (paths: string[]) => void;
  /** 进入 / 离开窗口，用来切换高亮遮罩 */
  onHover?: (over: boolean) => void;
}

/**
 * 订阅 webview 的文件拖拽事件。
 *
 * 这里必须自己保证「卸载后不再响应」：`getCurrentWebview().onDragDropEvent()`
 * 是异步返回 unlisten 的（内部要连发 4 个 listen），而 React StrictMode 会在
 * 挂载后立刻跑一次 clean → 再挂载，此时 promise 还没 resolve，
 * 直接 `return () => unlisten?.()` 会漏掉这 4 个监听。
 * 漏掉的监听不会随页面卸载消失，于是拖文件到别的页面时，
 * 旧页面的回调照样触发（典型症状：批量页弹「一次最多配对两个文件」）。
 */
export function useFileDrop({ onPaths, onHover }: FileDropOptions) {
  const handlers = useRef({ onPaths, onHover });
  handlers.current = { onPaths, onHover };

  useEffect(() => {
    if (!isTauri()) return;
    let unlisten: (() => void) | null = null;
    let cancelled = false;

    void getCurrentWebview()
      .onDragDropEvent((e) => {
        const { onPaths: onPathsNow, onHover: onHoverNow } = handlers.current;
        if (e.payload.type === "over") onHoverNow?.(true);
        else if (e.payload.type === "leave") onHoverNow?.(false);
        else if (e.payload.type === "drop") {
          onHoverNow?.(false);
          onPathsNow(e.payload.paths.filter(Boolean));
        }
      })
      .then((fn) => {
        // 订阅回来时组件已经卸载：立刻退订，别让它变成全局残留
        if (cancelled) fn();
        else unlisten = fn;
      });

    return () => {
      cancelled = true;
      unlisten?.();
      unlisten = null;
    };
  }, []);
}
