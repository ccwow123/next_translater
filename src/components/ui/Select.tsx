import { ChevronDown } from "lucide-react";
import type { ComponentProps } from "react";
import { cn } from "@/lib/utils";

export interface SelectOption {
  value: string;
  label: string;
  disabled?: boolean;
}

export interface SelectGroup {
  label: string;
  options: SelectOption[];
}

export interface SelectProps extends Omit<ComponentProps<"select">, "size"> {
  options?: SelectOption[];
  groups?: SelectGroup[];
  label?: string;
  /** 未选中时的占位项（值为空串） */
  placeholder?: string;
  compact?: boolean;
}

export function Select({
  options,
  groups,
  label,
  placeholder,
  compact = false,
  className,
  id,
  ...rest
}: SelectProps) {
  const selectId = id ?? (label ? `sel-${label}` : undefined);

  return (
    <div className={cn("flex min-w-0 items-center gap-2", label && "flex-col items-stretch gap-1.5")}>
      {label ? (
        <label htmlFor={selectId} className="text-tiny font-medium text-fg-muted">
          {label}
        </label>
      ) : null}

      <div
        className={cn(
          "relative flex items-center rounded-control border border-line bg-bg-base",
          "transition-colors duration-120 hover:border-line-strong focus-within:border-accent/70",
          // h-* 给 select 的 h-full 一个确定高度，min-h-* 让字号放大时整体长高
          compact
            ? "h-7 min-h-[calc(28px*var(--font-scale,1))]"
            : "h-8 min-h-[calc(32px*var(--font-scale,1))]",
          className,
        )}
      >
        <select
          id={selectId}
          className={cn(
            "h-full w-full cursor-pointer appearance-none bg-bg-base pl-2.5 pr-7 text-body text-fg outline-none",
            "disabled:cursor-not-allowed disabled:text-fg-subtle",
          )}
          {...rest}
        >
          {placeholder ? <option value="">{placeholder}</option> : null}
          {options?.map((o) => (
            <option key={o.value} value={o.value} disabled={o.disabled}>
              {o.label}
            </option>
          ))}
          {groups?.map((g) => (
            <optgroup key={g.label} label={g.label}>
              {g.options.map((o) => (
                <option key={o.value} value={o.value} disabled={o.disabled}>
                  {o.label}
                </option>
              ))}
            </optgroup>
          ))}
        </select>
        <ChevronDown
          className="pointer-events-none absolute right-2 size-3.5 text-fg-subtle"
          strokeWidth={2.2}
        />
      </div>
    </div>
  );
}
