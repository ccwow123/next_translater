import { create } from "zustand";

/** 底部状态栏共享状态：任意页面都能上报一行状态 */
interface UiState {
  message: string;
  tone: "idle" | "busy" | "ok" | "error";
  /** 非空时状态栏右侧显示进度 */
  progress: { done: number; total: number } | null;

  setStatus: (message: string, tone?: UiState["tone"]) => void;
  setProgress: (p: UiState["progress"]) => void;
  reset: () => void;
}

export const useUi = create<UiState>((set) => ({
  message: "就绪",
  tone: "idle",
  progress: null,

  setStatus: (message, tone = "idle") => set({ message, tone }),
  setProgress: (progress) => set({ progress }),
  reset: () => set({ message: "就绪", tone: "idle", progress: null }),
}));
