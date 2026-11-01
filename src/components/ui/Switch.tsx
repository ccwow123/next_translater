import { cn } from "@/lib/utils";

export interface SwitchProps {
  checked: boolean;
  onChange: (v: boolean) => void;
  label?: string;
  hint?: string;
  disabled?: boolean;
}

export function Switch({ checked, onChange, label, hint, disabled }: SwitchProps) {
  return (
    <div className="flex items-center gap-2.5">
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cn(
          "relative h-[18px] w-[32px] shrink-0 rounded-full border transition-colors duration-160",
          "disabled:cursor-not-allowed disabled:opacity-45",
          checked
            ? "border-accent/60 bg-accent"
            : "border-line-strong bg-bg-elevated hover:border-fg-subtle",
        )}
      >
        <span
          className={cn(
            "absolute top-1/2 size-3 -translate-y-1/2 rounded-full bg-white shadow-sm transition-[left] duration-160",
            checked ? "left-[15px]" : "left-[2px]",
            !checked && "bg-fg-subtle",
          )}
        />
      </button>

      {label || hint ? (
        <div className="flex min-w-0 flex-col">
          {label ? <span className="text-tiny text-fg">{label}</span> : null}
          {hint ? <span className="text-tiny text-fg-subtle">{hint}</span> : null}
        </div>
      ) : null}
    </div>
  );
}
