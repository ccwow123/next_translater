import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

export interface TabItem {
  value: string;
  label: string;
  icon?: ReactNode;
  count?: number;
}

export interface TabsProps {
  items: TabItem[];
  value: string;
  onChange: (v: string) => void;
  /** 分段控件（填色底）或下划线式 */
  variant?: "segmented" | "underline";
  className?: string;
}

export function Tabs({ items, value, onChange, variant = "segmented", className }: TabsProps) {
  if (variant === "underline") {
    return (
      <div className={cn("flex items-center gap-1 border-b border-line", className)}>
        {items.map((it) => {
          const active = it.value === value;
          return (
            <button
              key={it.value}
              type="button"
              onClick={() => onChange(it.value)}
              className={cn(
                "-mb-px flex items-center gap-1.5 border-b-2 px-3 py-2 text-tiny font-medium transition-colors duration-120",
                active
                  ? "border-accent text-fg"
                  : "border-transparent text-fg-muted hover:text-fg",
              )}
            >
              {it.icon}
              {it.label}
              {typeof it.count === "number" ? (
                <span className="rounded-full bg-bg-elevated px-1.5 text-[11px] text-fg-subtle">
                  {it.count}
                </span>
              ) : null}
            </button>
          );
        })}
      </div>
    );
  }

  return (
    <div
      className={cn(
        "inline-flex items-center gap-0.5 rounded-control border border-line bg-bg-base p-0.5",
        className,
      )}
    >
      {items.map((it) => {
        const active = it.value === value;
        return (
          <button
            key={it.value}
            type="button"
            onClick={() => onChange(it.value)}
            className={cn(
              "flex items-center gap-1.5 rounded-[5px] px-2.5 py-1 text-tiny font-medium transition-colors duration-120",
              active
                ? "bg-bg-elevated text-fg shadow-panel"
                : "text-fg-muted hover:text-fg",
            )}
          >
            {it.icon}
            {it.label}
            {typeof it.count === "number" ? (
              <span className="text-[11px] text-fg-subtle">{it.count}</span>
            ) : null}
          </button>
        );
      })}
    </div>
  );
}
