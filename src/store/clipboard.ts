import { create } from "zustand";
import type { ClipboardSkippedPayload } from "@/lib/types";

/**
 * 翻译页输入框里的内容是谁写的：
 * - `program`：剪贴板自动填入的，下一次复制可以直接替换并重译
 * - `user`：用户敲过 / 粘过，锁定不再覆盖，直到点「恢复自动填入」
 */
export type InputOwner = "program" | "user";

/** 跳过原因；空串表示没跳过（与 Rust `clipboard://skipped` 的 reason 取值同源） */
export type SkipReason = ClipboardSkippedPayload["reason"] | "";

interface ClipboardState {
  /** 最近一次监听到的剪贴板文本（已 trim） */
  src: string;
  /** 自动翻译结果；空串表示还没有 */
  dst: string;
  /** 自动翻译是否在跑（仅影响胶囊文案） */
  running: boolean;
  /** 失败信息；非空时胶囊变红 */
  error: string;
  /** 跳过原因（too_long / same_language / busy）；空串表示没跳过 */
  skipped: SkipReason;
  /** 本次会话的临时暂停，不落盘；重启后跟随设置里的总开关 */
  paused: boolean;
  /** 递增序号：同一段文本再次复制也要能触发一次填入 */
  seq: number;
  owner: InputOwner;

  onText: (text: string, auto: boolean) => void;
  onTranslated: (dst: string) => void;
  onError: (message: string) => void;
  onSkipped: (reason: SkipReason) => void;
  setOwner: (owner: InputOwner) => void;
  setPaused: (paused: boolean) => void;
}

/** 纯内存 store：剪贴板内容绝不落盘（见 SECURITY.md） */
export const useClipboard = create<ClipboardState>((set) => ({
  src: "",
  dst: "",
  running: false,
  error: "",
  skipped: "",
  paused: false,
  seq: 0,
  owner: "program",

  onText: (text, auto) =>
    set((s) => ({
      src: text,
      // 新内容进来先清掉上一轮译文，避免「新原文 + 旧译文」并排展示
      dst: "",
      running: auto,
      error: "",
      skipped: "",
      seq: s.seq + 1,
    })),

  onTranslated: (dst) => set({ dst, running: false, error: "", skipped: "" }),
  onError: (message) => set({ dst: "", running: false, error: message }),
  onSkipped: (reason) => set({ running: false, skipped: reason, error: "" }),
  setOwner: (owner) => set({ owner }),
  setPaused: (paused) => set({ paused }),
}));
