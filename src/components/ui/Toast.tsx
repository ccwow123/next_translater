import { AlertTriangle, CheckCircle2, Info, X } from "lucide-react";
import { create } from "zustand";
import { cn } from "@/lib/utils";

type Kind = "success" | "error" | "info";

interface ToastItem {
  id: number;
  kind: Kind;
  text: string;
}

interface ToastState {
  items: ToastItem[];
  push: (kind: Kind, text: string) => void;
  remove: (id: number) => void;
}

let seq = 0;

const useToastStore = create<ToastState>((set) => ({
  items: [],
  push: (kind, text) => {
    const id = ++seq;
    set((s) => ({ items: [...s.items.slice(-3), { id, kind, text }] }));
    setTimeout(() => set((s) => ({ items: s.items.filter((t) => t.id !== id) })), 3600);
  },
  remove: (id) => set((s) => ({ items: s.items.filter((t) => t.id !== id) })),
}));

/** 全局调用入口：toast.success("已保存") */
export const toast = {
  success: (text: string) => useToastStore.getState().push("success", text),
  error: (text: string) => useToastStore.getState().push("error", text),
  info: (text: string) => useToastStore.getState().push("info", text),
};

const ICONS: Record<Kind, typeof Info> = {
  success: CheckCircle2,
  error: AlertTriangle,
  info: Info,
};

const TONES: Record<Kind, string> = {
  success: "border-success/35 text-success",
  error: "border-danger/35 text-danger",
  info: "border-accent/35 text-accent",
};

export function Toaster() {
  const items = useToastStore((s) => s.items);
  const remove = useToastStore((s) => s.remove);

  return (
    <div className="pointer-events-none fixed bottom-9 right-4 z-[60] flex w-[320px] flex-col gap-2">
      {items.map((t) => {
        const Icon = ICONS[t.kind];
        return (
          <div
            key={t.id}
            className={cn(
              "pointer-events-auto flex items-start gap-2 rounded-panel border bg-bg-elevated/95 px-3 py-2.5",
              "shadow-overlay backdrop-blur animate-fadeUp",
              TONES[t.kind],
            )}
          >
            <Icon className="mt-0.5 size-3.5 shrink-0" strokeWidth={2.2} />
            <span className="min-w-0 flex-1 text-tiny leading-relaxed text-fg">{t.text}</span>
            <button
              type="button"
              onClick={() => remove(t.id)}
              className="rounded p-0.5 text-fg-subtle transition-colors duration-120 hover:text-fg"
              aria-label="关闭"
            >
              <X className="size-3" strokeWidth={2.4} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
