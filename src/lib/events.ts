import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export const isTauri = () =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const inTauri = isTauri;

/** 订阅后端事件；不在 Tauri 里时返回空清理函数，避免开发期报错 */
export function onEvent<T>(name: string, cb: (payload: T) => void): UnlistenFn {
  if (!inTauri()) return () => undefined;
  let unlisten: UnlistenFn | null = null;
  let cancelled = false;

  void listen<T>(name, (e) => cb(e.payload)).then((fn) => {
    if (cancelled) fn();
    else unlisten = fn;
  });

  return () => {
    cancelled = true;
    unlisten?.();
  };
}

/** 把高频事件合并到下一帧，避免每 100ms 一条把渲染线程打满 */
export function rafThrottle<A extends unknown[]>(fn: (...args: A) => void) {
  let scheduled = false;
  let lastArgs: A;
  return (...args: A) => {
    lastArgs = args;
    if (scheduled) return;
    scheduled = true;
    requestAnimationFrame(() => {
      scheduled = false;
      fn(...lastArgs);
    });
  };
}
