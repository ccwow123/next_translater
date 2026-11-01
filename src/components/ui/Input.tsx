import { Eye, EyeOff } from "lucide-react";
import { useState, type ComponentProps, type ReactNode } from "react";
import { cn } from "@/lib/utils";
import { SETTINGS } from "@/lib/strings";

export interface InputProps extends Omit<ComponentProps<"input">, "size"> {
  label?: string;
  hint?: ReactNode;
  error?: string;
  /** 密文输入：右侧带眼睛切换 */
  secret?: boolean;
  suffix?: ReactNode;
}

export function Input({
  label,
  hint,
  error,
  secret = false,
  suffix,
  className,
  id,
  type = "text",
  ...rest
}: InputProps) {
  const [reveal, setReveal] = useState(false);
  const inputId = id ?? (label ? `in-${label}` : undefined);
  const actualType = secret ? (reveal ? "text" : "password") : type;

  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      {label ? (
        <label
          htmlFor={inputId}
          className="text-tiny font-medium text-fg-muted"
        >
          {label}
        </label>
      ) : null}

      <div
        className={cn(
          "group flex h-8 min-h-[calc(32px*var(--font-scale,1))] items-center gap-1",
          "rounded-control border bg-bg-base px-2.5",
          "transition-colors duration-120",
          error
            ? "border-danger/60"
            : "border-line focus-within:border-accent/70 hover:border-line-strong",
        )}
      >
        <input
          id={inputId}
          type={actualType}
          className={cn(
            "min-w-0 flex-1 bg-transparent text-body text-fg outline-none",
            "placeholder:text-fg-subtle disabled:cursor-not-allowed disabled:text-fg-subtle",
            className,
          )}
          {...rest}
        />
        {suffix}
        {secret ? (
          <button
            type="button"
            onClick={() => setReveal((v) => !v)}
            title={reveal ? SETTINGS.secretHide : SETTINGS.secretShow}
            className="shrink-0 rounded p-0.5 text-fg-subtle transition-colors duration-120 hover:text-fg"
          >
            {reveal ? (
              <EyeOff className="size-3.5" strokeWidth={2} />
            ) : (
              <Eye className="size-3.5" strokeWidth={2} />
            )}
          </button>
        ) : null}
      </div>

      {error ? (
        <span className="text-tiny text-danger">{error}</span>
      ) : hint ? (
        <span className="text-tiny text-fg-subtle">{hint}</span>
      ) : null}
    </div>
  );
}
