import { Check, Monitor, Moon, Sun } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { SETTINGS } from "@/lib/strings";
import type { Accent, Theme } from "@/lib/types";
import { cn } from "@/lib/utils";
import { useConfig } from "@/store/config";

const THEMES: { value: Theme; label: string; icon: LucideIcon; preview: string }[] = [
  { value: "dark", label: SETTINGS.themeDark, icon: Moon, preview: "bg-[#0e1116]" },
  { value: "light", label: SETTINGS.themeLight, icon: Sun, preview: "bg-[#f7f8fa]" },
  { value: "system", label: SETTINGS.themeSystem, icon: Monitor, preview: "bg-gradient-to-r from-[#0e1116] to-[#f7f8fa]" },
];

const ACCENTS: { value: Accent; label: string; color: string }[] = [
  { value: "blue", label: "蓝", color: "#2f6fed" },
  { value: "violet", label: "紫", color: "#8b5cf6" },
  { value: "teal", label: "青", color: "#14b8a6" },
  { value: "amber", label: "琥珀", color: "#d97706" },
  { value: "rose", label: "玫瑰", color: "#e11d48" },
];

export function Appearance() {
  const theme = useConfig((s) => s.config.theme);
  const accent = useConfig((s) => s.config.accent);
  const patch = useConfig((s) => s.patch);

  return (
    <div className="flex max-w-[560px] flex-col gap-6">
      <section className="flex flex-col gap-2.5">
        <h2 className="text-section text-fg">主题</h2>
        <div className="grid grid-cols-3 gap-2.5">
          {THEMES.map((t) => {
            const Icon = t.icon;
            const active = theme === t.value;
            return (
              <button
                key={t.value}
                type="button"
                onClick={() => patch({ theme: t.value })}
                className={cn(
                  "group relative overflow-hidden rounded-panel border p-2.5 text-left transition-colors duration-120",
                  active
                    ? "border-accent/70 bg-accent/8"
                    : "border-line bg-bg-surface hover:border-line-strong",
                )}
              >
                <div
                  className={cn(
                    "mb-2 h-14 w-full rounded-[6px] ring-1 ring-inset ring-black/10",
                    t.preview,
                  )}
                />
                <div className="flex items-center gap-1.5">
                  <Icon className={cn("size-3.5", active ? "text-accent" : "text-fg-subtle")} strokeWidth={2} />
                  <span className={cn("text-tiny", active ? "text-fg" : "text-fg-muted")}>
                    {t.label}
                  </span>
                  {active ? (
                    <Check className="ml-auto size-3.5 text-accent" strokeWidth={2.6} />
                  ) : null}
                </div>
              </button>
            );
          })}
        </div>
      </section>

      <section className="flex flex-col gap-2.5">
        <h2 className="text-section text-fg">{SETTINGS.accent}</h2>
        <div className="flex items-center gap-2">
          {ACCENTS.map((a) => {
            const active = accent === a.value;
            return (
              <button
                key={a.value}
                type="button"
                title={a.label}
                onClick={() => patch({ accent: a.value })}
                className={cn(
                  "flex size-7 items-center justify-center rounded-full border-2 transition-transform duration-120",
                  active ? "scale-105 border-fg/70" : "border-transparent hover:scale-105",
                )}
                style={{ backgroundColor: a.color }}
              >
                {active ? <Check className="size-3.5 text-white" strokeWidth={3} /> : null}
              </button>
            );
          })}
        </div>
        <p className="text-tiny text-fg-subtle">强调色立即生效，不需要保存。</p>
      </section>
    </div>
  );
}
