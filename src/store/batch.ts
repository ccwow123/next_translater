import { create } from "zustand";
import { toast } from "@/components/ui/Toast";
import { ipc } from "@/lib/ipc";
import type { BatchStatus, FileEntry, ScanOptions } from "@/lib/types";
import { useConfig } from "./config";
import { useUi } from "./ui";

export type BatchFilter = "all" | "pending" | "running" | "done" | "failed" | "skipped";

export interface EntryState {
  s: BatchStatus;
  msg: string;
}

/** 可持久化的批量选项 */
export interface BatchOptions {
  skipExisting: boolean;
  /** 空 = 写回源文件旁边 */
  outDir: string;
  /** 文件名后缀，空 = 默认「-目标语言翻译」 */
  suffix: string;
  keepTree: boolean;
  /** 逗号分隔的扩展名，空 = 内置白名单 */
  exts: string;
  /** 逗号分隔的排除目录名 / 文件名 */
  excludes: string;
}

const LS_KEY = "batch-options:v1";
const DEFAULT_OPTIONS: BatchOptions = {
  skipExisting: true,
  outDir: "",
  suffix: "",
  keepTree: true,
  exts: "",
  excludes: ".git, node_modules, target, dist, .svn",
};

function loadOptions(): BatchOptions {
  try {
    const raw = localStorage.getItem(LS_KEY);
    if (!raw) return DEFAULT_OPTIONS;
    const parsed = JSON.parse(raw) as Partial<BatchOptions>;
    return { ...DEFAULT_OPTIONS, ...parsed };
  } catch {
    return DEFAULT_OPTIONS;
  }
}

function saveOptions(o: BatchOptions) {
  try {
    localStorage.setItem(LS_KEY, JSON.stringify(o));
  } catch {
    /* 隐私模式下写不进去，忽略 */
  }
}

function splitList(v: string): string[] {
  return v
    .split(/[,，\n]/)
    .map((s) => s.trim())
    .filter(Boolean);
}

interface BatchState extends BatchOptions {
  entries: FileEntry[];
  status: Record<string, EntryState>;
  job: number | null;
  /** 本次 job 提交的路径顺序，事件缺 path 时按 index 反查 */
  jobPaths: string[];
  running: boolean;
  paused: boolean;
  starting: boolean;
  report: string;
  progress: { done: number; total: number } | null;
  filter: BatchFilter;
  query: string;
  sort: "name" | "chars";

  setOptions: (patch: Partial<BatchOptions>) => void;
  setFilter: (f: BatchFilter) => void;
  setQuery: (q: string) => void;
  setSort: (s: "name" | "chars") => void;

  add: (list: FileEntry[]) => number;
  loadFromPaths: (paths: string[]) => Promise<void>;
  /** 按当前输出/扫描设置重新预检列表里的文件（刷新「已有译文」标记与落点） */
  rescan: () => Promise<void>;
  remove: (path: string) => void;
  clear: () => void;

  start: () => Promise<void>;
  rerunFailed: () => Promise<void>;
  pause: () => Promise<void>;
  resume: () => Promise<void>;
  cancel: () => Promise<void>;
  restore: () => Promise<void>;

  /* 事件入口，由 lib/batchBridge 调用 */
  onFile: (job: number, index: number, path: string, s: BatchStatus, msg: string) => void;
  onProgress: (job: number, done: number, total: number) => void;
  onReport: (job: number, path: string, summary: string) => void;
  onError: (job: number, message: string) => void;
}

export const useBatch = create<BatchState>((set, get) => ({
  ...loadOptions(),

  entries: [],
  status: {},
  job: null,
  jobPaths: [],
  running: false,
  paused: false,
  starting: false,
  report: "",
  progress: null,
  filter: "all",
  query: "",
  sort: "name",

  setOptions: (patch) => {
    const next = { ...get(), ...patch };
    const o: BatchOptions = {
      skipExisting: next.skipExisting,
      outDir: next.outDir,
      suffix: next.suffix,
      keepTree: next.keepTree,
      exts: next.exts,
      excludes: next.excludes,
    };
    saveOptions(o);
    set(patch);
  },

  setFilter: (filter) => set({ filter }),
  setQuery: (query) => set({ query }),
  setSort: (sort) => set({ sort }),

  add: (list) => {
    if (!list.length) return 0;
    const seen = new Set(get().entries.map((e) => e.path));
    const fresh = list.filter((e) => !seen.has(e.path));
    if (fresh.length) set({ entries: [...get().entries, ...fresh] });
    return fresh.length;
  },

  loadFromPaths: async (paths) => {
    if (!paths.length) return;
    const s = get();
    const options: ScanOptions = {
      to: useConfig.getState().config.to,
      exts: splitList(s.exts),
      excludes: splitList(s.excludes),
      out: { dir: s.outDir.trim(), suffix: s.suffix.trim(), keep_tree: s.keepTree },
    };
    const list = await ipc.batchScan(paths, options).catch((e) => {
      toast.error(String(e));
      return [];
    });
    if (!list.length) {
      toast.info("这些路径里没有可翻译的文本文件");
      return;
    }
    const added = get().add(list);
    const skipped = list.filter((e) => e.out_exists && get().skipExisting).length;
    useUi.getState().setStatus(
      added
        ? `已加入 ${added} 个文件${skipped ? `（${skipped} 个已有译文，将跳过）` : ""}`
        : `没有新增文件（${list.length} 个已在列表中）`,
      "ok",
    );
  },

  rescan: async () => {
    const s = get();
    if (!s.entries.length) return;
    const options: ScanOptions = {
      to: useConfig.getState().config.to,
      exts: splitList(s.exts),
      excludes: splitList(s.excludes),
      out: { dir: s.outDir.trim(), suffix: s.suffix.trim(), keep_tree: s.keepTree },
    };
    const list = await ipc
      .batchScan(
        s.entries.map((e) => e.path),
        options,
      )
      .catch((e) => {
        toast.error(String(e));
        return [];
      });
    if (!list.length) return;
    // 只刷新条目本身，状态与进度保持不动
    set({ entries: list });
    toast.success("已按当前设置重新扫描");
  },

  remove: (path) => {
    set({
      entries: get().entries.filter((e) => e.path !== path),
      status: Object.fromEntries(Object.entries(get().status).filter(([k]) => k !== path)),
    });
  },

  clear: () => set({ entries: [], status: {}, report: "", progress: null }),

  start: async () => {
    const s = get();
    if (!s.entries.length || s.running) return;
    await launch(s.entries, {});
  },

  rerunFailed: async () => {
    const s = get();
    if (s.running) return;
    const failed = s.entries.filter((e) => s.status[e.path]?.s === "failed");
    if (!failed.length) {
      toast.info("没有失败的文件");
      return;
    }
    // 旧结果先清掉，避免重跑期间还挂着上一轮的状态
    const next = { ...s.status };
    for (const e of failed) delete next[e.path];
    set({ status: next });
    toast.info(`正在重跑 ${failed.length} 个失败文件`);
    // 重跑不能跳过已存在译文，否则上次写了一半的文件会直接跳过
    await launch(failed, { keepStatus: true, skipExisting: false });
  },

  pause: async () => {
    const { job, running } = get();
    if (job === null || !running) return;
    await ipc.batchPause(job).catch(() => false);
    set({ paused: true });
    useUi.getState().setStatus("已暂停", "idle");
  },

  resume: async () => {
    const { job, running } = get();
    if (job === null || !running) return;
    await ipc.batchResume(job).catch(() => false);
    set({ paused: false });
    useUi.getState().setStatus("已继续", "busy");
  },

  cancel: async () => {
    const { job, running } = get();
    if (job === null || !running) return;
    await ipc.batchCancel(job).catch(() => false);
    useUi.getState().setStatus("正在停止…", "idle");
  },

  /** 切页回来 / 重开窗口：把后端仍在跑的 job 状态拉回来 */
  restore: async () => {
    const active = await ipc.batchActive().catch(() => null);
    const id = active ?? get().job;
    if (!id) return;
    const rows = await ipc.batchRows(id).catch(() => []);
    if (!rows.length) {
      if (!active) set({ job: null, running: false, paused: false, progress: null });
      return;
    }
    const status: Record<string, EntryState> = { ...get().status };
    let done = 0;
    for (const r of rows) {
      status[r.path] = { s: r.status, msg: r.message };
      if (r.status !== "pending" && r.status !== "running") done += 1;
    }
    // 有 active 才说明还活着；否则是上次没收尾的残局，把未完成项标成已停止
    if (!active) {
      for (const r of rows) {
        if (r.status === "pending" || r.status === "running") {
          status[r.path] = { s: "pending", msg: "已停止" };
        }
      }
    }
    set({
      status,
      // 列表空了（重开窗口/清空过）就按后端行重建，至少能继续看进度
      entries: get().entries.length
        ? get().entries
        : rows.map((r) => ({
            path: r.path,
            name: r.name,
            chars: r.chars,
            tokens: r.tokens,
            out_path: "",
            out_exists: false,
          })),
      job: active ? id : null,
      running: Boolean(active),
      paused: false,
      progress: active ? { done, total: rows.length } : null,
    });
    if (active) useUi.getState().setStatus("批量翻译仍在后台运行", "busy");
  },

  onFile: (job, index, path, s, msg) => {
    const cur = get();
    if (cur.job !== null && job < cur.job) return;
    const key = path || cur.jobPaths[index] || "";
    if (!key) return;
    set({ status: { ...cur.status, [key]: { s, msg } } });
  },

  onProgress: (job, done, total) => {
    const cur = get();
    if (cur.job !== null && job < cur.job) return;
    set({ progress: { done, total } });
    useUi.getState().setProgress({ done, total });
  },

  onReport: (job, path, summary) => {
    const cur = get();
    if (cur.job !== null && job < cur.job) return;
    set({ report: path, running: false, paused: false, job: null, progress: null });
    useUi.getState().setProgress(null);
    useUi.getState().setStatus(summary, "ok");
    toast.success(summary);
  },

  onError: (job, message) => {
    const cur = get();
    if (cur.job !== null && job < cur.job) return;
    set({ running: false, paused: false, job: null, progress: null });
    useUi.getState().setProgress(null);
    useUi.getState().setStatus(message, "error");
    toast.error(message);
  },
}));

/** 真正发起一批；entries 由调用方给定，状态是否清空也由调用方决定 */
async function launch(list: FileEntry[], opts: { keepStatus?: boolean; skipExisting?: boolean }) {
  const set = useBatch.setState;
  const get = useBatch.getState;
  const cfg = useConfig.getState().config;
  const paths = list.map((e) => e.path);

  if (!opts.keepStatus) set({ status: {} });
  set({ starting: true, report: "", paused: false, progress: { done: 0, total: paths.length } });
  useUi.getState().setStatus("批量翻译中…", "busy");

  const req = {
    paths,
    backend: cfg.backend as never,
    from: cfg.from,
    to: cfg.to,
    system: cfg.system,
    max_tokens: cfg.max_tokens,
    retry: cfg.retry,
    parallel: cfg.parallel,
    skip_existing: opts.skipExisting ?? get().skipExisting,
    out: { dir: get().outDir.trim(), suffix: get().suffix.trim(), keep_tree: get().keepTree },
    exts: splitList(get().exts),
    excludes: splitList(get().excludes),
  };

  try {
    const job = await ipc.batchStart(req);
    set({ job, jobPaths: paths, running: true, starting: false });
  } catch (e) {
    set({ starting: false, progress: null, running: false });
    useUi.getState().setProgress(null);
    useUi.getState().setStatus(String(e), "error");
    toast.error(String(e));
  }
}

/** 供「加入批量」这类外部入口使用：按当前选项扫描后追加 */
export async function addPathsToBatch(paths: string[]) {
  await useBatch.getState().loadFromPaths(paths);
}
