import { X } from "lucide-react";
import { useEffect, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { cn } from "@/lib/utils";

export interface DialogProps {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: ReactNode;
  children?: ReactNode;
  footer?: ReactNode;
  width?: string;
  /** 关闭按钮是否禁用（如导入进行中） */
  dismissable?: boolean;
}

export function Dialog({
  open,
  onClose,
  title,
  description,
  children,
  footer,
  width = "max-w-[520px]",
  dismissable = true,
}: DialogProps) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && dismissable) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, dismissable, onClose]);

  if (!open) return null;

  return createPortal(
    <div className="fixed inset-0 z-50 flex items-center justify-center p-6">
      <div
        className="absolute inset-0 bg-black/55 backdrop-blur-[2px] animate-in fade-in duration-160"
        onClick={() => dismissable && onClose()}
      />
      <div
        role="dialog"
        aria-modal="true"
        aria-label={title}
        className={cn(
          "relative flex w-full flex-col overflow-hidden rounded-panel border border-line-strong",
          "bg-bg-surface shadow-overlay animate-in fade-in zoom-in-[0.985] duration-160",
          width,
        )}
      >
        <div className="flex items-start gap-3 border-b border-line px-4 py-3">
          <div className="min-w-0 flex-1">
            <h2 className="text-body font-semibold text-fg">{title}</h2>
            {description ? (
              <p className="mt-1 text-tiny leading-relaxed text-fg-muted">{description}</p>
            ) : null}
          </div>
          {dismissable ? (
            <button
              type="button"
              onClick={onClose}
              className="-mr-1 rounded p-1 text-fg-subtle transition-colors duration-120 hover:bg-bg-hover hover:text-fg"
              aria-label="关闭"
            >
              <X className="size-4" strokeWidth={2} />
            </button>
          ) : null}
        </div>

        <div className="max-h-[62vh] overflow-auto px-4 py-3.5">{children}</div>

        {footer ? (
          <div className="flex items-center justify-end gap-2 border-t border-line bg-bg-base/40 px-4 py-2.5">
            {footer}
          </div>
        ) : null}
      </div>
    </div>,
    document.body,
  );
}
