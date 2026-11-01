import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

/** Tailwind 类名合并：后写的同类工具类覆盖前面的 */
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
