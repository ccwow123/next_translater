import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppConfig,
  BatchRow,
  ConfigLoadResult,
  BatchStartReq,
  BridgeDoc,
  FileEntry,
  ImportOptions,
  LegacyPreview,
  LogLine,
  ProbeResult,
  ScanOptions,
  Segment,
  SegmentMode,
  SelectionConfig,
  TestResult,
  TranslateStartReq,
  WindowBehaviorReq,
} from "./types";

/** Tauri 未就绪时的统一错误，避免每次调用都炸出未捕获 promise */
function fail<T>(cmd: string): Promise<T> {
  return Promise.reject(new Error(`后端未就绪：${cmd}`));
}

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri()) return fail<T>(cmd);
  return invoke<T>(cmd, args);
}

export const ipc = {
  /* ── 配置 ─────────────────────────────────────────── */
  configLoad: () => call<ConfigLoadResult>("config_load"),
  configSave: (config: AppConfig) => call<void>("config_save", { config }),
  configImportPreview: () => call<LegacyPreview | null>("config_import_preview"),
  configImport: (options: ImportOptions) =>
    call<{ config: AppConfig; imported: number }>("config_import", { options }),
  configDismissLegacy: () => call<void>("config_dismiss_legacy"),

  /* ── 窗口与剪贴板 ─────────────────────────────────── */
  /** 置顶 / 贴边收起：点击即时生效，不等 400ms 防抖落盘 */
  windowApply: (req: WindowBehaviorReq) => call<void>("window_apply", { req }),
  /** 状态栏的会话级暂停，不落盘 */
  clipboardSetPaused: (paused: boolean) => call<void>("clipboard_set_paused", { paused }),

  /* ── 划词翻译 ─────────────────────────────────────── */
  /** 划词设置即时生效（重注册热键 / 钩子），落盘仍走 config_save */
  selectionApply: (config: SelectionConfig) => call<void>("selection_apply", { config }),
  selectionHide: () => call<void>("selection_hide"),
  /** 复制浮层译文；同时告诉剪贴板监控这是自己的产物，避免再翻一遍 */
  selectionCopy: (text: string) => call<void>("selection_copy", { text }),
  /** 把浮层当前的译文替换回源程序选区（无参：内容由后端记住） */
  popupReplace: () => call<void>("popup_replace"),

  /* ── 翻译 ─────────────────────────────────────────── */
  translateStart: (req: TranslateStartReq) => call<number>("translate_start", { req }),
  translateCancel: (job: number) => call<void>("translate_cancel", { job }),

  /* ── 文件 ─────────────────────────────────────────── */
  fileRead: (path: string) => call<{ path: string; text: string }>("file_read", { path }),
  fileWrite: (path: string, text: string) => call<void>("file_write", { path, text }),
  desktopReportPath: () => call<string>("desktop_report_path"),

  /** 选文件：走官方 dialog 插件（渲染进程侧调用，无需额外 Rust 命令） */
  pickOpenFile: (extensions: string[] = ["md", "markdown", "txt", "text", "json"]) =>
    open({ multiple: false, directory: false, filters: [{ name: "文本文件", extensions }] })
      .then((p) => (typeof p === "string" ? p : null))
      .catch(() => null),

  pickOpenFiles: (extensions: string[] = ["md", "markdown", "txt", "text", "json"]) =>
    open({ multiple: true, directory: false, filters: [{ name: "文本文件", extensions }] })
      .then((p) => (Array.isArray(p) ? p : p ? [p] : []))
      .catch(() => []),

  pickSaveFile: (defaultPath: string) =>
    save({ defaultPath })
      .then((p) => (typeof p === "string" ? p : null))
      .catch(() => null),

  pickDirectory: () =>
    open({ directory: true, multiple: false })
      .then((p) => (typeof p === "string" ? p : null))
      .catch(() => null),

  /* ── 模型与连通性 ─────────────────────────────────── */
  modelsList: (backend: string) => call<string[]>("models_list", { backend }),
  /** 目标语言下拉：按当前后端从 Rust 拉取（text/lang.rs 是唯一数据源） */
  languagesList: (backend: string) => call<string[]>("languages_list", { backend }),
  connectionTest: (backend: string) => call<TestResult>("connection_test", { backend }),
  /** 用表单里未保存的地址/密钥测试连通性并拉取模型 */
  openaiProbe: (baseUrl: string, apiKey: string) =>
    call<ProbeResult>("openai_probe", { baseUrl, apiKey }),

  /* ── 批量 ─────────────────────────────────────────── */
  batchScan: (inputs: string[], options?: ScanOptions) =>
    call<FileEntry[]>("batch_scan", { inputs, options: options ?? null }),
  batchStart: (req: BatchStartReq) => call<number>("batch_start", { req }),
  batchPause: (job: number) => call<void>("batch_pause", { job }),
  batchResume: (job: number) => call<void>("batch_resume", { job }),
  batchCancel: (job: number) => call<void>("batch_cancel", { job }),
  batchRows: (job: number) => call<BatchRow[]>("batch_rows", { job }),
  /** 当前仍在运行的任务号；切页回来 / 重开窗口时用来恢复视图 */
  batchActive: () => call<number | null>("batch_active"),

  /* ── 系统外壳 ─────────────────────────────────────── */
  pathOpen: (path: string) => call<void>("path_open", { path }),
  pathReveal: (path: string) => call<void>("path_reveal", { path }),

  /* ── 双向编辑 ─────────────────────────────────────── */
  editorRead: (paths: string[]) =>
    call<{ src: string; dst: string; by_sentence: boolean }>("editor_read", { paths }),
  editorSegment: (src: string, dst: string, bySentence: boolean) =>
    call<Segment[]>("editor_segment", { src, dst, bySentence }),
  editorTranslateOne: (req: {
    text: string;
    backend: string;
    from: string;
    to: string;
    system: string;
    max_tokens: number;
    retry: number;
  }) => call<string>("editor_translate_one", { req }),
  editorExport: (path: string, segments: { src: string; dst: string }[]) =>
    call<void>("editor_export", { path, segments }),

  /* ── 日志 ─────────────────────────────────────────── */
  logsTail: (n: number) => call<LogLine[]>("logs_tail", { n }),
  logsOpenDir: () => call<void>("logs_open_dir"),

  /* ── 对外桥 ───────────────────────────────────────── */
  /** 协议说明全文（编译期嵌入 exe）+ 当前 exe 路径 + 启动开关 */
  bridgeDoc: () => call<BridgeDoc>("bridge_doc"),
};
