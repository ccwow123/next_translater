import { Loader2 } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import { cn } from "@/lib/utils";

type Variant = "primary" | "secondary" | "ghost" | "danger" | "subtle";
type Size = "sm" | "md";

const VARIANTS: Record<Variant, string> = {
  primary:
    "bg-accent text-white hover:bg-accent-hover active:brightness-95 shadow-[inset_0_1px_0_rgb(255_255_255/0.10)]",
  secondary:
    "bg-bg-surface text-fg border border-line hover:bg-bg-hover hover:border-line-strong",
  ghost: "text-fg-muted hover:text-fg hover:bg-bg-hover",
  danger:
    "bg-danger/12 text-danger border border-danger/30 hover:bg-danger/20 hover:border-danger/45",
  subtle: "bg-accent/12 text-accent hover:bg-accent/20",
};

/** 高度随 --font-scale 走，字号调大时按钮跟着长高，避免文字贴边 */
const SIZES: Record<Size, string> = {
  sm: "min-h-[calc(28px*var(--font-scale,1))] px-2.5 text-tiny rounded-control",
  md: "min-h-[calc(32px*var(--font-scale,1))] px-3 text-body rounded-control",
};

export interface ButtonProps extends Omit<ComponentProps<"button">, "children"> {
  variant?: Variant;
  size?: Size;
  loading?: boolean;
  icon?: ReactNode;
  children?: ReactNode;
}

export function Button({
  variant = "secondary",
  size = "md",
  loading = false,
  icon,
  children,
  className,
  disabled,
  type = "button",
  ...rest
}: ButtonProps) {
  return (
    <button
      type={type}
      disabled={disabled || loading}
      className={cn(
        "inline-flex select-none items-center justify-center gap-1.5 whitespace-nowrap font-medium",
        "transition-[background-color,border-color,color,opacity] duration-120",
        "disabled:cursor-not-allowed disabled:opacity-45",
        VARIANTS[variant],
        SIZES[size],
        className,
      )}
      {...rest}
    >
      {loading ? (
        <Loader2 className="size-3.5 animate-spin" strokeWidth={2.2} />
      ) : (
        icon
      )}
      {children}
    </button>
  );
}

/** 纯图标按钮，用于工具条 */
export function IconButton({
  variant = "ghost",
  size = "md",
  className,
  children,
  ...rest
}: ButtonProps) {
  return (
    <Button
      variant={variant}
      size={size}
      className={cn(
        "!px-0",
        size === "sm"
          ? "min-w-[calc(28px*var(--font-scale,1))]"
          : "min-w-[calc(32px*var(--font-scale,1))]",
        className,
      )}
      {...rest}
    >
      {children}
    </Button>
  );
}
