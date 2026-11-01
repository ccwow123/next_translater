import { NAV } from "./strings";

export type PageKey = "translate" | "batch" | "editor" | "settings";

export interface PageMeta {
  key: PageKey;
  label: string;
  hint: string;
}

export const PAGES: PageMeta[] = [
  { key: "translate", label: NAV.translate, hint: "翻译单篇文本或文件" },
  { key: "batch", label: NAV.batch, hint: "批量翻译文件夹" },
  { key: "editor", label: NAV.editor, hint: "逐段校对与反译" },
  { key: "settings", label: NAV.settings, hint: "后端、提示词与外观" },
];
