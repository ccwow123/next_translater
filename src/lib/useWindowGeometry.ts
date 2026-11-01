import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect } from "react";
import { isTauri } from "@/lib/events";
import { useConfig } from "@/store/config";

/** 宽或高小于它一定不是真实窗口尺寸（收起条带只有 4~24px），不记录 */
const MIN_RECORD = 200;
/** 变化小于 2px 不写 store，避免拖动过程把配置刷爆 */
const MIN_DELTA = 2;
/** 拖动结束后的静默期，之后才写一次（再叠加 patch 自身的 400ms 防抖） */
const SETTLE = 500;

/**
 * 记录窗口位置与尺寸，供下次启动还原。
 *
 * 语义与 Rust 侧一一对应：`innerSize()` → `window.w/h`（`set_size` 用），
 * `outerPosition()` → `window.x/y`（`set_position` 用）。两者都是物理像素，
 * 不做 DPI 换算。
 *
 * 事件只当触发器：拖动过程中 `onMoved` 会密集触发，所以先静默 500ms 再读一次真实值。
 */
export function useWindowGeometry() {
  useEffect(() => {
    if (!isTauri()) return;
    const win = getCurrentWindow();
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | null = null;
    let offs: (() => void)[] = [];

    const record = async () => {
      if (disposed) return;
      try {
        const [size, pos] = await Promise.all([win.innerSize(), win.outerPosition()]);
        // 收起态（窄条）绝不落盘，否则下次启动会以 8px 窗口出现
        if (size.width < MIN_RECORD || size.height < MIN_RECORD) return;

        const cur = useConfig.getState().config.window;
        const same =
          Math.abs(size.width - cur.w) < MIN_DELTA &&
          Math.abs(size.height - cur.h) < MIN_DELTA &&
          Math.abs(pos.x - (cur.x ?? 0)) < MIN_DELTA &&
          Math.abs(pos.y - (cur.y ?? 0)) < MIN_DELTA;
        if (same) return;

        useConfig.getState().patch({
          window: { ...cur, w: size.width, h: size.height, x: pos.x, y: pos.y },
        });
      } catch (e) {
        // 拿不到几何就只是「记不住位置」，不该影响使用
        console.warn("[window] 记录窗口几何失败", e);
      }
    };

    const schedule = () => {
      if (timer) clearTimeout(timer);
      timer = setTimeout(() => void record(), SETTLE);
    };

    void Promise.all([win.onMoved(schedule), win.onResized(schedule)])
      .then((fns) => {
        if (disposed) fns.forEach((fn) => fn());
        else offs = fns;
      })
      .catch((e) => console.warn("[window] 订阅窗口几何事件失败", e));

    return () => {
      disposed = true;
      if (timer) clearTimeout(timer);
      offs.forEach((fn) => fn());
    };
  }, []);
}
