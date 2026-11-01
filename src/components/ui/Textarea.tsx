import type { ComponentProps } from "react";
import { cn } from "@/lib/utils";

export interface TextareaProps extends ComponentProps<"textarea"> {
  label?: string;
  hint?: string;
  mono?: boolean;
  /** 去掉边框与背景，用于纯文本编辑区套在外层容器里 */
  bare?: boolean;
}

export function Textarea({
  label,
  hint,
  mono = false,
  bare = false,
  className,
  id,
  ...rest
}: TextareaProps) {
  const areaId = id ?? (label ? `ta-${label}` : undefined);

  const area = (
    <textarea
      id={areaId}
      spellCheck={false}
      className={cn(
        "min-h-0 w-full flex-1 resize-none bg-transparent text-body leading-[1.65] text-fg outline-none",
        "placeholder:text-fg-subtle",
        mono && "font-mono text-code leading-[1.6]",
        bare
          ? "px-3 py-2.5"
          : cn(
              "rounded-panel border border-line bg-bg-surface px-3 py-2.5",
              "transition-colors duration-120 hover:border-line-strong focus:border-accent/60",
            ),
        className,
      )}
      {...rest}
    />
  );

  if (!label && !hint) return area;

  return (
    <div className="flex min-h-0 min-w-0 flex-col gap-1.5">
      {label ? (
        <label htmlFor={areaId} className="text-tiny font-medium text-fg-muted">
          {label}
        </label>
      ) : null}
      {area}
      {hint ? <span className="text-tiny text-fg-subtle">{hint}</span> : null}
    </div>
  );
}
