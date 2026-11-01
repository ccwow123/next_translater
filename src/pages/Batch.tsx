import { useVirtualizer } from "@tanstack/react-virtual";
import { FolderOpen, ListTree, Pause, Play, Square } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { BackendSelect, LangPair } from "@/components/BackendSelect";
import { PageHeader } from "@/components/PageHeader";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { toast } from "@/components/ui/Toast";
import { onEvent } from "@/lib/events";
import { ipc } from "@/lib/ipc";
import { BATCH } from "@/lib/strings";
import type { FileEntry } from "@/lib/types";
import { cn } from "@/lib/utils";
import { useConfig } from "@/store/config";
import { useUi } from "@/store/ui";

export interface BatchPageProps {
  hint: string;
}

type Status = "pending" | "running" | "done" | "warn" | "failed" | "skipped";

/** 100% 字号下的行高基准；实际行高按 --font-scale 等比放大 */
const ROW_HEIGHT_BASE = 30;

const STATUS_TEXT: Record<Status, string> = {
  pending: BATCH.statusPending,
  running: BATCH.statusRunning,
  done: BATCH.statusDone,
  warn: BATCH.statusWarn,
  failed: BATCH.statusFailed,
  skipped: BATCH.statusSkipped,
};

const STATUS_TONE: Record<Status, string> = {
  pending: "text-fg-subtle",
  running: "text-accent",
  done: "text-success",
  warn: "text-warn",
  failed: "text-danger",
  skipped: "text-fg-subtle",
};

export function BatchPage({ hint }: BatchPageProps) {
  const [entries, setEntries] = useState<FileEntry[]>([]);
  const [status, setStatus] = useState<Record<string, { s: Status; msg: string }>>({});
  const [job, setJob] = useState<number | null>(null);
  const [running, setRunning] = useState(false);
  const [paused, setPaused] = useState(false);
  const [report, setReport] = useState("");
  const scrollRef = useRef<HTMLDivElement>(null);

  const config = useConfig((s) => s.config);
  const patch = useConfig((s) => s.patch);
  const setStatusBar = useUi((s) => s.setStatus);
  const setProgress = useUi((s) => s.setProgress);

  const stats = useMemo(() => {
    const chars = entries.reduce((a, e) => a + e.chars, 0);
    const tokens = entries.reduce((a, e) => a + e.tokens, 0);
    const failed = Object.values(status).filter((v) => v.s === "failed").length;
    return { count: entries.length, chars, tokens, failed };
  }, [entries, status]);

  // 列表行高跟随界面字号，大字时行不至于挤在一起
  const rowHeight = Math.round((ROW_HEIGHT_BASE * (config.font_scale || 100)) / 100);

  const virtualizer = useVirtualizer({
    count: entries.length,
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

  useEffect(() => {
    const offFile = onEvent<{ job: number; index: number; status: Status; message: string }>(
      "batch://file",
      (e) => {
        const entry = entries[e.index];
        if (!entry) return;
        setStatus((prev) => ({ ...prev, [entry.path]: { s: e.status, msg: e.message } }));
      },
    );
    const offProgress = onEvent<{ job: number; done: number; total: number }>(
      "batch://progress",
      (e) => setProgress({ done: e.done, total: e.total }),
    );
    const offReport = onEvent<{ job: number; path: string; summary: string }>(
      "batch://report",
      (e) => {
        setReport(e.path);
        setRunning(false);
        setPaused(false);
        setJob(null);
        setProgress(null);
        setStatusBar(e.summary, "ok");
        toast.success(e.summary);
      },
    );
    const offError = onEvent<{ job: number; message: string }>("batch://error", (e) => {
      setRunning(false);
      setPaused(false);
      setJob(null);
      setProgress(null);
      setStatusBar(e.message, "error");
      toast.error(e.message);
    });
    return () => {
      offFile();
      offProgress();
      offReport();
      offError();
    };
  }, [entries, setProgress, setStatusBar]);

  const addEntries = (list: FileEntry[]) => {
    setEntries((prev) => {
      const seen = new Set(prev.map((p) => p.path));
      const merged = [...prev, ...list.filter((e) => !seen.has(e.path))];
      return merged;
    });
    setStatusBar(`已加入 ${list.length} 个文件`, "ok");
  };

  const pickDir = async () => {
    const dir = await ipc.pickDirectory();
    if (!dir) return;
    const list = await ipc.batchScan([dir]).catch((e) => {
      toast.error(String(e));
      return [];
    });
    if (!list.length) {
      toast.info("该目录里没有可翻译的文本文件");
      return;
    }
    addEntries(list);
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
    const list = await ipc.batchScan(paths).catch((e) => {
      toast.error(String(e));
      return [];
    });
    addEntries(list);
  };

  const start = async () => {
    if (!entries.length) return;
    setStatus({});
    setReport("");
    setRunning(true);
    setPaused(false);
    setProgress({ done: 0, total: entries.length });
    setStatusBar("批量翻译中…", "busy");

    await ipc
      .batchStart({
        paths: entries.map((e) => e.path),
        backend: config.backend as never,
        from: config.from,
        to: config.to,
        system: config.system,
        max_tokens: config.max_tokens,
        retry: config.retry,
        parallel: config.parallel,
        skip_existing: true,
      })
      .then(setJob)
      .catch((e) => {
        setRunning(false);
        setProgress(null);
        setStatusBar(String(e), "error");
        toast.error(String(e));
      });
  };

  const togglePause = async () => {
    if (job === null) return;
    if (paused) {
      await ipc.batchResume(job).catch(() => false);
      setPaused(false);
      setStatusBar("已继续", "busy");
    } else {
      await ipc.batchPause(job).catch(() => false);
      setPaused(true);
      setStatusBar("已暂停", "idle");
    }
  };

  const stop = async () => {
    if (job === null) return;
    await ipc.batchCancel(job).catch(() => false);
    setStatusBar("正在停止…", "idle");
  };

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
          <span className="mx-1 h-4 w-px bg-line" />
          <Button size="sm" variant="primary" onClick={start} disabled={!entries.length || running}>
            {BATCH.start}
          </Button>
          <Button
            size="sm"
            variant="secondary"
            icon={paused ? <Play className="size-3.5" /> : <Pause className="size-3.5" />}
            onClick={togglePause}
            disabled={!running}
          >
            {paused ? BATCH.resume : BATCH.pause}
          </Button>
          <Button
            size="sm"
            variant="danger"
            icon={<Square className="size-3.5" />}
            onClick={stop}
            disabled={!running}
          >
            {BATCH.stop}
          </Button>

          <span className="ml-auto flex items-center gap-2">
            <span className="text-tiny text-fg-muted">{BATCH.parallel}</span>
            <Input
              type="number"
              min={1}
              max={8}
              value={config.parallel}
              onChange={(e) => patch({ parallel: Math.max(1, Number(e.target.value) || 1) })}
              className="w-12 text-center"
            />
          </span>
        </div>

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

        <section className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-panel border border-line bg-bg-surface">
          <div className="grid shrink-0 grid-cols-[1fr_90px_90px_84px] border-b border-line bg-bg-base/50 text-tiny font-medium text-fg-subtle">
            <div className="px-3 py-1.5">{BATCH.colFile}</div>
            <div className="px-2 py-1.5 text-right">{BATCH.colChars}</div>
            <div className="px-2 py-1.5 text-right">{BATCH.colTokens}</div>
            <div className="px-3 py-1.5">{BATCH.colStatus}</div>
          </div>

          {entries.length === 0 ? (
            <div className="flex flex-1 items-center justify-center px-6">
              <p className="max-w-[380px] text-center text-tiny leading-relaxed text-fg-subtle">
                {BATCH.empty}
              </p>
            </div>
          ) : (
            <div ref={scrollRef} className="min-h-0 flex-1 overflow-auto">
              <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
                {virtualizer.getVirtualItems().map((item) => {
                  const entry = entries[item.index];
                  const st = status[entry.path];
                  return (
                    <div
                      key={entry.path}
                      className="absolute left-0 top-0 grid w-full grid-cols-[1fr_90px_90px_84px] border-b border-line/60 text-tiny hover:bg-bg-hover/40"
                      style={{ height: item.size, transform: `translateY(${item.start}px)` }}
                    >
                      <div className="flex min-w-0 items-center gap-2 px-3">
                        <span className="min-w-0 truncate text-fg" title={entry.path}>
                          {entry.name}
                        </span>
                      </div>
                      <div className="flex items-center justify-end px-2 font-mono text-micro text-fg-subtle">
                        {entry.chars}
                      </div>
                      <div className="flex items-center justify-end px-2 font-mono text-micro text-fg-subtle">
                        {entry.tokens}
                      </div>
                      <div
                        className={cn(
                          "flex items-center px-3",
                          STATUS_TONE[st?.s ?? "pending"],
                        )}
                        title={st?.msg}
                      >
                        {STATUS_TEXT[st?.s ?? "pending"]}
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
            {report ? (
              <span className="ml-auto truncate" title={report}>
                {BATCH.reportAt(report)}
              </span>
            ) : null}
          </div>
        </section>
      </div>
    </>
  );
}
