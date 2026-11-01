import { Pin, PinOff } from "lucide-react";
import { BEHAVIOR } from "@/lib/strings";
import { cn } from "@/lib/utils";
import { useConfig } from "@/store/config";

/**
 * 侧边栏「设置」下方的窗口图钉。
 *
 * 与设置页的开关共用 `useConfig.setWindowBehavior`：先 patch 配置（400ms 防抖落盘），
 * 再下发 `window_apply` 立刻生效，两个入口不会走偏。
 */
export function PinToggle() {
  const on = useConfig((s) => s.config.window.always_on_top);
  const setWindowBehavior = useConfig((s) => s.setWindowBehavior);
  const Icon = on ? Pin : PinOff;

  return (
    <button
      type="button"
      aria-pressed={on}
      title={BEHAVIOR.pinHint}
      onClick={() => setWindowBehavior({ always_on_top: !on })}
      className={cn(
        "group relative flex flex-col items-center gap-1 rounded-panel py-2.5",
        "transition-colors duration-120",
        on ? "bg-accent/12 text-fg" : "text-fg-muted hover:bg-bg-hover hover:text-fg",
      )}
    >
      <span
        className={cn(
          "absolute left-0 top-1/2 h-5 w-[3px] -translate-y-1/2 rounded-r-full bg-accent",
          "transition-opacity duration-160",
          on ? "opacity-100" : "opacity-0",
        )}
      />
      <Icon
        className={cn("size-[18px] transition-colors duration-120", on && "text-accent")}
        strokeWidth={1.9}
      />
      <span className="text-micro font-medium leading-none">
        {on ? BEHAVIOR.pinned : BEHAVIOR.pin}
      </span>
    </button>
  );
}
