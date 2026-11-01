import { create } from "zustand";
import type { PageKey } from "@/lib/nav";

/**
 * 页面级导航放在 store 里：批量页要把某个文件丢到「双向编辑」校对，
 * 翻译页/双向编辑页也要能跳到批量页，页面之间不能只靠 props 传。
 */
interface NavState {
  page: PageKey;
  /** 跳到双向编辑时要预载的文件路径，取走即清空 */
  editorPath: string;
  goto: (page: PageKey) => void;
  openInEditor: (path: string) => void;
  takeEditorPath: () => string;
}

export const useNav = create<NavState>((set, get) => ({
  page: "translate",
  editorPath: "",

  goto: (page) => set({ page }),
  openInEditor: (editorPath) => set({ page: "editor", editorPath }),
  takeEditorPath: () => {
    const p = get().editorPath;
    if (p) set({ editorPath: "" });
    return p;
  },
}));
