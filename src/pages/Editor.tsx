import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Download, FilePlus2, FileText, GitCompareArrows } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BackendSelect, LangPair } from "@/components/BackendSelect";
import { EditorRow } from "@/components/EditorRow";
import { PageHeader } from "@/components/PageHeader";
import { Button } from "@/components/ui/Button";
import { Tabs } from "@/components/ui/Tabs";
import { toast } from "@/components/ui/Toast";
import { isTauri } from "@/lib/events";
import { ipc } from "@/lib/ipc";
import { EDITOR } from "@/lib/strings";
import type { Segment } from "@/lib/types";
import { useConfig } from "@/store/config";
import { useUi } from "@/store/ui";

export interface EditorPageProps {
  hint: string;
}

type Filter = "all" | "idle" | "done" | "error";

/** 100% 字号下的行高基准；实际行高按 --font-scale 等比放大 */
const ROW_HEIGHT_BASE = 96;

export function EditorPage({ hint }: EditorPageProps) {
  const [segments, setSegments] = useState<Segment[]>([]);
  const [bySentence, setBySentence] = useState(false);
  const [filter, setFilter] = useState<Filter>("all");
  const [busy, setBusy] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [sourcePath, setSourcePath] = useState("");
  const scrollRef = useRef<HTMLDivElement>(null);

  const config = useConfig((s) => s.config);
  const setStatus = useUi((s) => s.setStatus);

  // 行高跟随界面字号：130% 时文本框更高，行高必须同步，否则内容会被压扁
  const rowHeight = Math.round((ROW_HEIGHT_BASE * (config.font_scale || 100)) / 100);

  const visible = useMemo(() => {
    if (filter === "all") return segments;
    return segments.filter((s) => s.status === filter);
  }, [segments, filter]);

  const virtualizer = useVirtualizer({
    count: visible.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    overscan: 6,
  });

  // 字号变化后丢弃已测出的旧行高，重新按新基准估算
  const measuredRowHeight = useRef(rowHeight);
  useEffect(() => {
    if (measuredRowHeight.current === rowHeight) return;
    measuredRowHeight.current = rowHeight;
    virtualizer.measure();
  }, [rowHeight, virtualizer]);

  const patchAt = useCallback(
    (index: number, patch: Partial<Segment>) => {
      setSegments((prev) => {
        const target = visible[index];
        if (!target) return prev;
        return prev.map((s) => (s.index === target.index ? { ...s, ...patch } : s));
      });
    },
    [visible],
  );

  /** 载入若干文件：1 个当原文，2 个时第二个当译文 */
  const loadPaths = useCallback(
    async (paths: string[]) => {
      const picked = paths.slice(0, 2);
      if (!picked.length) return;
      const res = await ipc.editorRead(picked).catch((e) => {
        toast.error(String(e));
        return null;
      });
      if (!res) return;
      setSourcePath(picked[0]);
      setBySentence(res.by_sentence);
      const segs = await ipc.editorSegment(res.src, res.dst, res.by_sentence).catch(() => []);
      setSegments(segs);
      setStatus(`已载入 ${segs.length} 段`, "ok");
    },
    [setStatus],
  );

  const load = async (pair: boolean) => {
    if (pair) {
      const picked = await ipc.pickOpenFiles();
      if (picked.length < 2) {
        if (picked.length === 1) toast.info("配对模式需要同时选中原文与译文两个文件");
        return;
      }
      await loadPaths(picked.slice(0, 2));
    } else {
      const one = await ipc.pickOpenFile();
      if (!one) return;
      await loadPaths([one]);
    }
  };

  // 拖拽载入：拖入 1 个文件当原文，2 个及以上取前两个做原文+译文配对
  useEffect(() => {
    if (!isTauri()) return;
    let unlisten: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent((e) => {
        if (e.payload.type === "over") setDragging(true);
        else if (e.payload.type === "leave") setDragging(false);
        else if (e.payload.type === "drop") {
          setDragging(false);
          const paths = e.payload.paths.filter(Boolean);
          if (paths.length > 2) toast.info("一次最多配对两个文件，已取前两个");
          if (paths.length) void loadPaths(paths);
        }
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => unlisten?.();
  }, [loadPaths]);

  const resegment = async (sentence: boolean) => {
    if (!segments.length) {
      setBySentence(sentence);
      return;
    }
    const src = segments.map((s) => s.src).join("\n\n");
    const dst = segments.map((s) => s.dst).join("\n\n");
    const segs = await ipc.editorSegment(src, dst, sentence).catch(() => []);
    setBySentence(sentence);
    setSegments(segs);
    setStatus(`已按${sentence ? "句子" : "段落"}重新分段，共 ${segs.length} 段`, "ok");
  };

  const translateRange = async (reverse: boolean) => {
    const targets = segments.filter((s) => s.status !== "done" && s.src.trim() && s.dst.trim() === "");
    if (!targets.length) {
      toast.info("没有需要翻译的段");
      return;
    }
    setBusy(true);
    setStatus(reverse ? "批量反译中…" : "批量正译中…", "busy");

    for (const seg of targets) {
      setSegments((prev) =>
        prev.map((s) => (s.index === seg.index ? { ...s, status: "running" } : s)),
      );
      const text = reverse ? seg.dst : seg.src;
      const out = await ipc
        .editorTranslateOne({
          text,
          backend: config.backend as never,
          from: reverse ? config.to : config.from,
          to: reverse ? config.from : config.to,
          system: config.system,
          max_tokens: config.max_tokens,
          retry: config.retry,
        })
        .catch((e) => {
          setSegments((prev) =>
            prev.map((s) =>
              s.index === seg.index ? { ...s, status: "error", message: String(e) } : s,
            ),
          );
          return null;
        });
      if (out === null) continue;
      setSegments((prev) =>
        prev.map((s) =>
          s.index === seg.index
            ? reverse
              ? { ...s, src: out, status: "done", message: "" }
              : { ...s, dst: out, status: "done", message: "" }
            : s,
        ),
      );
    }

    setBusy(false);
    setStatus("批量处理完成", "ok");
  };

  const translateOne = async (seg: Segment, reverse: boolean) => {
    setSegments((prev) =>
      prev.map((s) => (s.index === seg.index ? { ...s, status: "running" } : s)),
    );
    const text = reverse ? seg.dst : seg.src;
    await ipc
      .editorTranslateOne({
        text,
        backend: config.backend as never,
        from: reverse ? config.to : config.from,
        to: reverse ? config.from : config.to,
        system: config.system,
        max_tokens: config.max_tokens,
        retry: config.retry,
      })
      .then((out) => {
        setSegments((prev) =>
          prev.map((s) =>
            s.index === seg.index
              ? reverse
                ? { ...s, src: out, status: "done" }
                : { ...s, dst: out, status: "done" }
              : s,
          ),
        );
      })
      .catch((e) => {
        setSegments((prev) =>
          prev.map((s) =>
            s.index === seg.index ? { ...s, status: "error", message: String(e) } : s,
          ),
        );
        toast.error(String(e));
      });
  };

  const insertAfter = (seg: Segment) => {
    setSegments((prev) => {
      const next = [...prev];
      const at = next.findIndex((s) => s.index === seg.index);
      next.splice(at + 1, 0, {
        index: 0,
        src: "",
        dst: "",
        status: "idle",
        message: "",
      });
      return next.map((s, i) => ({ ...s, index: i }));
    });
  };

  const remove = (seg: Segment) => {
    setSegments((prev) =>
      prev.filter((s) => s.index !== seg.index).map((s, i) => ({ ...s, index: i })),
    );
  };

  const exportFile = async () => {
    if (!segments.length) return;
    const suggested = sourcePath
      ? sourcePath.replace(/(\.[^.\\/]+)?$/, `-${config.to}翻译$1`)
      : "译文.md";
    const path = await ipc.pickSaveFile(suggested.split(/[\\/]/).pop() ?? "译文.md");
    if (!path) return;
    await ipc
      .editorExport(
        path,
        segments.map((s) => ({ src: s.src, dst: s.dst })),
      )
      .then(() => {
        toast.success("已导出");
        setStatus(`已导出到 ${path}`, "ok");
      })
      .catch((e) => toast.error(String(e)));
  };

  return (
    <>
      <PageHeader title="双向编辑" hint={hint}>
        <BackendSelect />
        <LangPair />
      </PageHeader>

      <div className="flex min-h-0 flex-1 flex-col gap-2.5 p-3">
        <div className="flex shrink-0 flex-wrap items-center gap-1.5">
          <Button
            size="sm"
            variant="secondary"
            icon={<FileText className="size-3.5" />}
            onClick={() => load(false)}
          >
            {EDITOR.loadSource}
          </Button>
          <Button
            size="sm"
            variant="secondary"
            icon={<FilePlus2 className="size-3.5" />}
            onClick={() => load(true)}
          >
            {EDITOR.loadPair}
          </Button>

          <Tabs
            className="ml-1"
            value={bySentence ? "sentence" : "paragraph"}
            onChange={(v) => resegment(v === "sentence")}
            items={[
              { value: "paragraph", label: EDITOR.paragraph },
              { value: "sentence", label: EDITOR.sentence },
            ]}
          />

          <span className="mx-1 h-4 w-px bg-line" />

          <Button
            size="sm"
            variant="secondary"
            icon={<GitCompareArrows className="size-3.5" />}
            disabled={busy || !segments.length}
            onClick={() => translateRange(false)}
          >
            {EDITOR.translateAll}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            disabled={busy || !segments.length}
            onClick={() => translateRange(true)}
          >
            {EDITOR.reverseAll}
          </Button>

          <Button
            size="sm"
            variant="ghost"
            icon={<Download className="size-3.5" />}
            className="ml-auto"
            disabled={!segments.length}
            onClick={exportFile}
          >
            {EDITOR.export}
          </Button>
        </div>

        <section className="relative flex min-h-0 flex-1 flex-col overflow-hidden rounded-panel border border-line bg-bg-surface">
          <div className="flex h-8 shrink-0 items-center gap-2 border-b border-line bg-bg-base/50 px-2">
            <div className="grid flex-1 grid-cols-[52px_1fr_1fr_88px] text-tiny font-medium text-fg-subtle">
              <div className="px-3">{EDITOR.colIndex}</div>
              <div className="border-l border-line/60 px-3">{EDITOR.colSource}</div>
              <div className="border-l border-line/60 px-3">{EDITOR.colTarget}</div>
              <div className="text-center">操作</div>
            </div>
            <Tabs
              value={filter}
              onChange={(v) => setFilter(v as Filter)}
              items={[
                { value: "all", label: EDITOR.filterAll, count: segments.length },
                {
                  value: "idle",
                  label: EDITOR.filterIdle,
                  count: segments.filter((s) => s.status === "idle").length,
                },
                {
                  value: "done",
                  label: EDITOR.filterDone,
                  count: segments.filter((s) => s.status === "done").length,
                },
                {
                  value: "error",
                  label: EDITOR.filterError,
                  count: segments.filter((s) => s.status === "error").length,
                },
              ]}
            />
          </div>

          {segments.length === 0 ? (
            <div className="flex flex-1 items-center justify-center px-6">
              <p className="max-w-[360px] text-center text-tiny leading-relaxed text-fg-subtle">
                {EDITOR.empty}
              </p>
            </div>
          ) : (
            <div ref={scrollRef} className="min-h-0 flex-1 overflow-auto">
              <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
                {virtualizer.getVirtualItems().map((item) => {
                  const seg = visible[item.index];
                  return (
                    <div
                      key={seg.index}
                      className="absolute left-0 top-0 w-full"
                      style={{ height: item.size, transform: `translateY(${item.start}px)` }}
                    >
                      <EditorRow
                        seg={seg}
                        onPatch={(patch) => patchAt(item.index, patch)}
                        onTranslate={() => translateOne(seg, false)}
                        onReverse={() => translateOne(seg, true)}
                        onInsert={() => insertAfter(seg)}
                        onDelete={() => remove(seg)}
                      />
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {dragging ? (
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center border-2 border-dashed border-accent/60 bg-accent/8">
              <span className="text-tiny text-accent">{EDITOR.dragging}</span>
            </div>
          ) : null}
        </section>
      </div>
    </>
  );
}
