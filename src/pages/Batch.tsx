import { useVirtualizer } from "@tanstack/react-virtual";
import {
  ExternalLink,
  FileSearch,
  FolderOpen,
  ListTree,
  Pause,
  Play,
  RotateCcw,
  Search,
  Settings2,
  Square,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { BackendSelect, LangPair } from "@/components/BackendSelect";
import { PageHeader } from "@/components/PageHeader";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Switch } from "@/components/ui/Switch";
import { Tabs } from "@/components/ui/Tabs";
import { toast } from "@/components/ui/Toast";
import { ipc } from "@/lib/ipc";
import { BATCH, COMMON } from "@/lib/strings";
import type { BatchStatus } from "@/lib/types";
import { useFileDrop } from "@/lib/useFileDrop";
import { cn } from "@/lib/utils";
import { useBatch, type BatchFilter } from "@/store/batch";
import { useConfig } from "@/store/config";
import { useNav } from "@/store/nav";
import { useUi } from "@/store/ui";

export interface BatchPageProps {
  hint: string;
}

/** 100% 字号下的行高基准；实际行高按 --font-scale 等比放大 */
const ROW_HEIGHT_BASE = 30;

const STATUS_TEXT: Record<BatchStatus, string> = {
  pending: BATCH.statusPending,
  running: BATCH.statusRunning,
  done: BATCH.statusDone,
  warn: BATCH.statusWarn,
  failed: BATCH.statusFailed,
  skipped: BATCH.statusSkipped,
};

const STATUS_TONE: Record<BatchStatus, string> = {
  pending: "text-fg-subtle",
  running: "text-accent",
  done: "text-success",
  warn: "text-warn",
  failed: "text-danger",
  skipped: "text-fg-subtle",
};

/** 并行被锁死为 1 的专用 API（官方 QPS 未核实，保守串行）；LLM 不限 */
const LOCKED_BACKENDS = ["tencent", "alicloud", "caiyun"];

const COLS = "grid-cols-[minmax(0,1fr)_76px_68px_148px_84px]";

export function BatchPage({ hint }: BatchPageProps) {
  const [dragging, setDragging] = useState(false);
  const [showOptions, setShowOptions] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);

  const entries = useBatch((s) => s.entries);
  const status = useBatch((s) => s.status);
  const job = useBatch((s) => s.job);
  const running = useBatch((s) => s.running);
  const starting = useBatch((s) => s.starting);
  const paused = useBatch((s) => s.paused);
  const report = useBatch((s) => s.report);
  const progress = useBatch((s) => s.progress);
  const filter = useBatch((s) => s.filter);
  const query = useBatch((s) => s.query);
  const sort = useBatch((s) => s.sort);
  const skipExisting = useBatch((s) => s.skipExisting);
  const setFilter = useBatch((s) => s.setFilter);
  const setQuery = useBatch((s) => s.setQuery);
  const setSort = useBatch((s) => s.setSort);
  const loadFromPaths = useBatch((s) => s.loadFromPaths);
  const remove = useBatch((s) => s.remove);
  const clear = useBatch((s) => s.clear);
  const start = useBatch((s) => s.start);
  const rerunFailed = useBatch((s) => s.rerunFailed);
  const pause = useBatch((s) => s.pause);
  const resume = useBatch((s) => s.resume);
  const cancel = useBatch((s) => s.cancel);
  const restore = useBatch((s) => s.restore);

  const config = useConfig((s) => s.config);
  const patch = useConfig((s) => s.patch);
  const setStatusBar = useUi((s) => s.setStatus);
  const openInEditor = useNav((s) => s.openInEditor);

  const locked = LOCKED_BACKENDS.includes(config.backend);
  const isBaidu = config.backend === "baidu";

  // 切页回来 / 重开页面：把还在后台跑的 job 状态拉回来
  useEffect(() => {
    void restore();
  }, [restore]);

  const stats = useMemo(() => {
    const chars = entries.reduce((a, e) => a + e.chars, 0);
    const tokens = entries.reduce((a, e) => a + e.tokens, 0);
    let failed = 0;
    let willSkip = 0;
    for (const e of entries) {
      if (status[e.path]?.s === "failed") failed += 1;
      else if (!status[e.path] && e.out_exists && skipExisting) willSkip += 1;
    }
    return { count: entries.length, chars, tokens, failed, willSkip };
  }, [entries, status, skipExisting]);

  const counts = useMemo(() => {
    const c: Record<BatchFilter, number> = {
      all: entries.length,
      pending: 0,
      running: 0,
      done: 0,
      failed: 0,
      skipped: 0,
    };
    for (const e of entries) {
      const s = status[e.path]?.s ?? "pending";
      if (s === "warn") c.done += 1;
      else c[s] += 1;
    }
    return c;
  }, [entries, status]);

  const rows = useMemo(() => {
    const q = query.trim().toLowerCase();
    let list = entries;
    if (filter !== "all") {
      list = list.filter((e) => {
        const s = status[e.path]?.s ?? "pending";
        if (filter === "done") return s === "done" || s === "warn";
        return s === filter;
      });
    }
    if (q) list = list.filter((e) => e.path.toLowerCase().includes(q));
    if (sort === "chars") list = [...list].sort((a, b) => b.chars - a.chars);
    return list;
  }, [entries, status, filter, query, sort]);

  // 列表行高跟随界面字号，大字时行不至于挤在一起
  const rowHeight = Math.round((ROW_HEIGHT_BASE * (config.font_scale || 100)) / 100);

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    overscan: 12,
  });

  const measuredRowHeight = useRef(rowHeight);
  useEffect(() => {
    if (measuredRowHeight.current === rowHeight) return;
    measuredRowHeight.current = rowHeight;
    virtualizer.measure();
  }, [rowHeight, virtualizer]);

  // 拖拽载入：拖入文件或文件夹都交给 batchScan 展开成待翻译条目
  useFileDrop({
    onPaths: (paths) => void loadFromPaths(paths),
    onHover: setDragging,
  });

  const pickDir = async () => {
    const dir = await ipc.pickDirectory();
    if (!dir) return;
    await loadFromPaths([dir]);
  };

  const readList = async () => {
    const file = await ipc.pickOpenFile(["txt"]);
    if (!file) return;
    const content = await ipc.fileRead(file).catch(() => null);
    if (!content) return;
    const paths = content.text
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter((l) => l && !l.startsWith("#"));
    if (!paths.length) {
      toast.info("清单里没有有效路径");
      return;
    }
    await loadFromPaths(paths);
  };

  const onClear = () => {
    if (running) {
      toast.info("任务运行中不能清空列表，请先停止");
      return;
    }
    if (!entries.length) return;
    if (!window.confirm(BATCH.clearConfirm)) return;
    clear();
    setStatusBar("列表已清空", "idle");
  };

  const openReport = async () => {
    if (!report) return;
    await ipc.pathOpen(report).catch(() => toast.error(BATCH.reportMissing));
  };

  const percent = progress && progress.total ? Math.round((progress.done / progress.total) * 100) : 0;

  return (
    <>
      <PageHeader title="批量" hint={hint}>
        <BackendSelect />
        <LangPair />
      </PageHeader>

      <div className="flex min-h-0 flex-1 flex-col gap-2.5 p-3">
        <div className="flex shrink-0 flex-wrap items-center gap-1.5">
          <Button size="sm" variant="secondary" icon={<FolderOpen className="size-3.5" />} onClick={pickDir}>
            {BATCH.pickDir}
          </Button>
          <Button size="sm" variant="secondary" icon={<ListTree className="size-3.5" />} onClick={readList}>
            {BATCH.readList}
          </Button>
          <Button
            size="sm"
            variant="secondary"
            icon={<Settings2 className="size-3.5" />}
            onClick={() => setShowOptions(true)}
          >
            {BATCH.options}
          </Button>
          <span className="mx-1 h-4 w-px bg-line" />
          <Button
            size="sm"
            variant="primary"
            onClick={() => void start()}
            disabled={!entries.length || running}
            loading={starting}
          >
            {BATCH.start}
          </Button>
          <Button
            size="sm"
            variant="secondary"
            icon={paused ? <Play className="size-3.5" /> : <Pause className="size-3.5" />}
            onClick={() => void (paused ? resume() : pause())}
            disabled={!running || job === null}
          >
            {paused ? BATCH.resume : BATCH.pause}
          </Button>
          <Button
            size="sm"
            variant="danger"
            icon={<Square className="size-3.5" />}
            onClick={() => void cancel()}
            disabled={!running || job === null}
          >
            {BATCH.stop}
          </Button>
          <Button
            size="sm"
            variant="secondary"
            icon={<RotateCcw className="size-3.5" />}
            title={BATCH.rerunHint}
            disabled={running || !stats.failed}
            onClick={() => void rerunFailed()}
          >
            {stats.failed ? `${BATCH.rerunFailed} (${stats.failed})` : BATCH.rerunFailed}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            icon={<Trash2 className="size-3.5" />}
            onClick={onClear}
            disabled={!entries.length || running}
          >
            {BATCH.clear}
          </Button>

          <span className="ml-auto flex items-center gap-2">
            <span className="text-tiny text-fg-muted">{BATCH.parallel}</span>
            <Input
              type="number"
              min={1}
              max={isBaidu ? 10 : 8}
              value={locked ? 1 : config.parallel}
              disabled={locked}
              title={locked ? BATCH.parallelLocked : undefined}
              onChange={(e) => patch({ parallel: Math.max(1, Number(e.target.value) || 1) })}
              className="w-12 text-center"
            />
            {locked ? (
              <span className="text-micro text-warn">{BATCH.parallelLocked}</span>
            ) : isBaidu ? (
              <span className="text-micro text-fg-subtle">{BATCH.parallelBaidu}</span>
            ) : null}
          </span>
        </div>

        {progress ? (
          <div className="flex shrink-0 items-center gap-3">
            <div className="h-1.5 min-w-0 flex-1 overflow-hidden rounded-full bg-bg-elevated">
              <div
                className="h-full rounded-full bg-accent transition-[width] duration-300"
                style={{ width: `${percent}%` }}
              />
            </div>
            <span className="shrink-0 font-mono text-micro text-fg-muted">
              {BATCH.progress(progress.done, progress.total)}
            </span>
          </div>
        ) : null}

        <div className="grid shrink-0 grid-cols-4 gap-2.5">
          {[
            { label: BATCH.files, value: stats.count },
            { label: BATCH.chars, value: stats.chars },
            { label: BATCH.tokens, value: stats.tokens },
            { label: BATCH.failed, value: stats.failed },
          ].map((s) => (
            <div key={s.label} className="rounded-panel border border-line bg-bg-surface px-3 py-2.5">
              <div className="text-tiny text-fg-subtle">{s.label}</div>
              <div className="mt-0.5 font-mono text-lg leading-tight text-fg">
                {s.value.toLocaleString("zh-CN")}
              </div>
            </div>
          ))}
        </div>

        <div className="flex shrink-0 flex-wrap items-center gap-2">
          <Tabs
            value={filter}
            onChange={(v) => setFilter(v as BatchFilter)}
            items={[
              { value: "all", label: BATCH.filterAll, count: counts.all },
              { value: "pending", label: BATCH.filterPending, count: counts.pending },
              { value: "running", label: BATCH.filterRunning, count: counts.running },
              { value: "done", label: BATCH.filterDone, count: counts.done },
              { value: "failed", label: BATCH.filterFailed, count: counts.failed },
              { value: "skipped", label: BATCH.filterSkipped, count: counts.skipped },
            ]}
          />
          <div className="relative">
            <Search className="pointer-events-none absolute left-2 top-1/2 size-3.5 -translate-y-1/2 text-fg-subtle" />
            <Input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={BATCH.searchPlaceholder}
              className="w-52 pl-7"
            />
            {query ? (
              <button
                type="button"
                onClick={() => setQuery("")}
                className="absolute right-1.5 top-1/2 -translate-y-1/2 rounded p-0.5 text-fg-subtle hover:text-fg"
                aria-label={COMMON.close}
              >
                <X className="size-3" />
              </button>
            ) : null}
          </div>
          <Select
            compact
            value={sort}
            onChange={(e) => setSort(e.target.value === "chars" ? "chars" : "name")}
            options={[
              { value: "name", label: BATCH.sortName },
              { value: "chars", label: BATCH.sortChars },
            ]}
            className="w-28"
          />
          {stats.willSkip ? (
            <span className="text-micro text-fg-subtle">{BATCH.willSkip(stats.willSkip)}</span>
          ) : null}
        </div>

        <section className="relative flex min-h-0 flex-1 flex-col overflow-hidden rounded-panel border border-line bg-bg-surface">
          <div
            className={cn(
              "grid shrink-0 border-b border-line bg-bg-base/50 text-tiny font-medium text-fg-subtle",
              COLS,
            )}
          >
            <div className="px-3 py-1.5">{BATCH.colFile}</div>
            <div className="px-2 py-1.5 text-right">{BATCH.colChars}</div>
            <div className="px-2 py-1.5 text-right">{BATCH.colTokens}</div>
            <div className="px-3 py-1.5">{BATCH.colStatus}</div>
            <div className="px-2 py-1.5 text-center">{BATCH.colActions}</div>
          </div>

          {entries.length === 0 ? (
            <div className="flex flex-1 items-center justify-center px-6">
              <p className="max-w-[380px] text-center text-tiny leading-relaxed text-fg-subtle">
                {BATCH.empty}
              </p>
            </div>
          ) : rows.length === 0 ? (
            <div className="flex flex-1 items-center justify-center px-6">
              <p className="text-tiny text-fg-subtle">{COMMON.empty}</p>
            </div>
          ) : (
            <div ref={scrollRef} className="min-h-0 flex-1 overflow-auto">
              <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
                {virtualizer.getVirtualItems().map((item) => {
                  const entry = rows[item.index];
                  const st = status[entry.path];
                  const stStatus = st?.s ?? "pending";
                  const pendingSkip = !st && entry.out_exists && skipExisting;
                  return (
                    <div
                      key={entry.path}
                      className={cn(
                        "absolute left-0 top-0 grid w-full border-b border-line/60 text-tiny hover:bg-bg-hover/40",
                        COLS,
                      )}
                      style={{ height: item.size, transform: `translateY(${item.start}px)` }}
                    >
                      <div className="flex min-w-0 items-center gap-2 px-3">
                        <button
                          type="button"
                          onClick={() => void ipc.pathReveal(entry.path)}
                          title={`${entry.path}\n${BATCH.revealFile}`}
                          className="min-w-0 truncate text-left text-fg hover:text-accent"
                        >
                          {entry.name}
                        </button>
                      </div>
                      <div className="flex items-center justify-end px-2 font-mono text-micro text-fg-subtle">
                        {entry.chars}
                      </div>
                      <div className="flex items-center justify-end px-2 font-mono text-micro text-fg-subtle">
                        {entry.tokens}
                      </div>
                      <div className="flex min-w-0 items-center gap-1.5 px-3">
                        <span className={cn("shrink-0", STATUS_TONE[stStatus])}>
                          {pendingSkip ? BATCH.statusSkipped : STATUS_TEXT[stStatus]}
                        </span>
                        <span
                          className="min-w-0 truncate text-micro text-fg-subtle"
                          title={st?.msg || (pendingSkip ? BATCH.outExists : "")}
                        >
                          {st?.msg || (pendingSkip ? BATCH.outExists : "")}
                        </span>
                      </div>
                      <div className="flex items-center justify-center gap-0.5 px-1">
                        <button
                          type="button"
                          onClick={() => openInEditor(entry.path)}
                          title={BATCH.proofread}
                          className="rounded p-1 text-fg-subtle transition-colors duration-120 hover:bg-bg-hover hover:text-accent"
                        >
                          <FileSearch className="size-3.5" />
                        </button>
                        <button
                          type="button"
                          disabled={!entry.out_exists && stStatus !== "done" && stStatus !== "warn"}
                          onClick={() => void ipc.pathOpen(entry.out_path).catch((e) => toast.error(String(e)))}
                          title={BATCH.openResult}
                          className="rounded p-1 text-fg-subtle transition-colors duration-120 hover:bg-bg-hover hover:text-accent disabled:opacity-35 disabled:hover:bg-transparent disabled:hover:text-fg-subtle"
                        >
                          <ExternalLink className="size-3.5" />
                        </button>
                        <button
                          type="button"
                          disabled={running}
                          onClick={() => remove(entry.path)}
                          title={BATCH.removeEntry}
                          className="rounded p-1 text-fg-subtle transition-colors duration-120 hover:bg-danger/15 hover:text-danger disabled:opacity-35 disabled:hover:bg-transparent disabled:hover:text-fg-subtle"
                        >
                          <Trash2 className="size-3.5" />
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          <div className="flex h-8 shrink-0 items-center gap-3 border-t border-line px-3 text-tiny text-fg-subtle">
            <span>
              {BATCH.files} {stats.count}
            </span>
            <span className="text-fg-subtle/60">·</span>
            <span>{stats.chars.toLocaleString("zh-CN")} 字符</span>
            {stats.willSkip ? (
              <>
                <span className="text-fg-subtle/60">·</span>
                <span className="text-warn">{BATCH.willSkip(stats.willSkip)}</span>
              </>
            ) : null}
            {report ? (
              <span className="ml-auto flex min-w-0 items-center gap-2">
                <span className="truncate" title={report}>
                  {BATCH.reportAt(report)}
                </span>
                <Button size="sm" variant="ghost" onClick={() => void openReport()}>
                  {BATCH.openReport}
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => void ipc.pathReveal(report).catch(() => toast.error(BATCH.reportMissing))}
                >
                  {BATCH.openReportDir}
                </Button>
              </span>
            ) : null}
          </div>

          {dragging ? (
            <div className="pointer-events-none absolute inset-0 z-10 flex items-center justify-center border-2 border-dashed border-accent/60 bg-accent/8">
              <span className="text-tiny text-accent">{BATCH.dragging}</span>
            </div>
          ) : null}
        </section>
      </div>

      <BatchOptionsDialog open={showOptions} onClose={() => setShowOptions(false)} />
    </>
  );
}

function BatchOptionsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const skipExisting = useBatch((s) => s.skipExisting);
  const outDir = useBatch((s) => s.outDir);
  const suffix = useBatch((s) => s.suffix);
  const keepTree = useBatch((s) => s.keepTree);
  const exts = useBatch((s) => s.exts);
  const excludes = useBatch((s) => s.excludes);
  const setOptions = useBatch((s) => s.setOptions);
  const rescan = useBatch((s) => s.rescan);
  const hasEntries = useBatch((s) => s.entries.length > 0);

  const pickOutDir = async () => {
    const dir = await ipc.pickDirectory();
    if (dir) setOptions({ outDir: dir });
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={BATCH.options}
      description={BATCH.optionsHint}
      width="max-w-[560px]"
      footer={
        <>
          <Button size="sm" variant="secondary" disabled={!hasEntries} onClick={() => void rescan()}>
            {BATCH.rescan}
          </Button>
          <Button size="sm" variant="primary" onClick={onClose}>
            {COMMON.close}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3.5">
        <Switch
          checked={skipExisting}
          onChange={(v) => setOptions({ skipExisting: v })}
          label={BATCH.skipExisting}
          hint={BATCH.skipExistingHint}
        />

        <div className="flex flex-col gap-1.5">
          <span className="text-tiny font-medium text-fg">{BATCH.outDir}</span>
          <div className="flex items-center gap-1.5">
            <Input
              value={outDir}
              readOnly
              placeholder={BATCH.outDirHint}
              className="min-w-0 flex-1"
              onChange={() => undefined}
            />
            <Button size="sm" variant="secondary" onClick={() => void pickOutDir()}>
              {BATCH.pickOutDir}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              disabled={!outDir}
              onClick={() => setOptions({ outDir: "" })}
            >
              {BATCH.outDirClear}
            </Button>
          </div>
          <span className="text-micro text-fg-subtle">{BATCH.outDirHint}</span>
        </div>

        <Input
          label={BATCH.suffix}
          value={suffix}
          placeholder="-en"
          hint={BATCH.suffixHint}
          onChange={(e) => setOptions({ suffix: e.target.value })}
        />

        <Switch
          checked={keepTree}
          onChange={(v) => setOptions({ keepTree: v })}
          label={BATCH.keepTree}
          hint={BATCH.keepTreeHint}
          disabled={!outDir}
        />

        <Input
          label={BATCH.exts}
          value={exts}
          placeholder="md, txt, json"
          hint={BATCH.extsHint}
          onChange={(e) => setOptions({ exts: e.target.value })}
        />

        <Input
          label={BATCH.excludes}
          value={excludes}
          placeholder=".git, node_modules"
          hint={BATCH.excludesHint}
          onChange={(e) => setOptions({ excludes: e.target.value })}
        />
      </div>
    </Dialog>
  );
}
