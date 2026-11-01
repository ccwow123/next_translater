import { Columns2, Layers, Languages, Settings2 } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { PinToggle } from "@/components/PinToggle";
import { PAGES, type PageKey } from "@/lib/nav";
import { APP } from "@/lib/strings";
import { cn } from "@/lib/utils";

const ICONS: Record<PageKey, LucideIcon> = {
  translate: Languages,
  batch: Layers,
  editor: Columns2,
  settings: Settings2,
};

export interface SidebarProps {
  active: PageKey;
  onChange: (key: PageKey) => void;
}

export function Sidebar({ active, onChange }: SidebarProps) {
  return (
    <aside className="fixed inset-y-0 left-0 z-30 flex w-[84px] flex-col border-r border-line bg-bg-surface">
      {/* 应用标记 */}
      <div className="flex h-12 shrink-0 items-center justify-center border-b border-line">
        <div className="flex size-7 items-center justify-center rounded-[7px] bg-accent/15 ring-1 ring-inset ring-accent/30">
          <Languages className="size-4 text-accent" strokeWidth={2.2} />
        </div>
      </div>

      {/* 导航 */}
      <nav className="flex flex-1 flex-col gap-1 p-2">
        {PAGES.map((page) => {
          const Icon = ICONS[page.key];
          const isActive = page.key === active;
          return (
            <button
              key={page.key}
              type="button"
              onClick={() => onChange(page.key)}
              title={page.hint}
              className={cn(
                "group relative flex flex-col items-center gap-1 rounded-panel py-2.5",
                "transition-colors duration-120",
                isActive
                  ? "bg-accent/12 text-fg"
                  : "text-fg-muted hover:bg-bg-hover hover:text-fg",
              )}
            >
              <span
                className={cn(
                  "absolute left-0 top-1/2 h-5 w-[3px] -translate-y-1/2 rounded-r-full bg-accent",
                  "transition-opacity duration-160",
                  isActive ? "opacity-100" : "opacity-0",
                )}
              />
              <Icon
                className={cn("size-[18px] transition-colors duration-120", isActive && "text-accent")}
                strokeWidth={1.9}
              />
              <span className="text-micro font-medium leading-none">{page.label}</span>
            </button>
          );
        })}

        {/* 导航之后是「窗口级」开关，与页面导航用一条分隔线隔开 */}
        <div className="mt-1 flex flex-col gap-1 border-t border-line pt-1">
          <PinToggle />
        </div>
      </nav>

      <div className="shrink-0 px-2 pb-2.5 text-center">
        <span className="font-mono text-nano tracking-tight text-fg-subtle">v{APP.version}</span>
      </div>
    </aside>
  );
}
