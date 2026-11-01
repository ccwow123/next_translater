import type { CSSProperties, ComponentProps } from "react";
import { cn } from "@/lib/utils";

export interface SliderProps
  extends Omit<ComponentProps<"input">, "type" | "value" | "defaultValue" | "onChange" | "min" | "max"> {
  value: number;
  min: number;
  max: number;
  onValueChange: (value: number) => void;
}

/**
 * 原生 range 的薄封装：轨道填充比例通过 --slider-pct 交给 index.css 的 .slider 类绘制，
 * 主色取 --accent，深浅主题都能自动适配。
 */
export function Slider({
  value,
  min,
  max,
  step = 1,
  onValueChange,
  className,
  disabled,
  ...rest
}: SliderProps) {
  const pct = max > min ? ((value - min) / (max - min)) * 100 : 0;

  return (
    <input
      type="range"
      min={min}
      max={max}
      step={step}
      value={value}
      disabled={disabled}
      onChange={(e) => onValueChange(Number(e.target.value))}
      style={{ "--slider-pct": `${Math.min(100, Math.max(0, pct))}%` } as CSSProperties}
      className={cn("slider", className)}
      {...rest}
    />
  );
}
