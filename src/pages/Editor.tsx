import { useVirtualizer } from "@tanstack/react-virtual";
import {
  ArrowDown,
  ArrowUp,
  Download,
  Eye,
  EyeOff,
  FilePlus2,
  FileText,
  GitCompareArrows,
  ListPlus,
  Redo2,
  Search,
  Undo2,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BackendSelect, LangPair } from "@/components/BackendSelect";
import { EditorRow } from "@/components/EditorRow";
import { PageHeader } from "@/components/PageHeader";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { Tabs } from "@/components/ui/Tabs";
import { toast } from "@/components/ui/Toast";
import { ipc } from "@/lib/ipc";
import { guessLang } from "@/lib/lang";
import { hashSrc, isStale, needsTranslate, stampSegments } from "@/lib/segment";
import { COMMON, EDITOR, LANG } from "@/lib/strings";
import type { Segment } from "@/lib/types";
import { useFileDrop } from "@/lib/useFileDrop";
import { addPathsToBatch } from "@/store/batch";
import { useConfig } from "@/store/config";
import { useNav } from "@/store/nav";
import { useUi } from "@/store/ui";

export interface EditorPageProps {
  hint: string;
}

type Filter = "all" | "idle" | "done" | "error";

/** 100% 字号下的行高基准；实际行高按 --font-scale 等比放大 */
const ROW_HEIGHT_BASE = 96;

/** 草稿存 localStorage：关掉窗口也不丢正在校对的段落 */
const DRAFT_KEY = "editor-draft:v1";
/** 超过这个字节数就不写草稿，避免撑爆 localStorage 配额 */
const DRAFT_LIMIT = 2_000_000;
/** 同一格连续输入的合并窗口 */
const MERGE_MS = 800;

/** 查找词按字面量处理，转义正则元字符 */
const escapeRx = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

export function EditorPage({ hint }: EditorPageProps) {
  const [segments, setSegments] = useState<Segment[]>([]);
  const [bySentence, setBySentence] = useState(false);
  const [filter, setFilter] = useState<Filter>("all");
  const [busy, setBusy] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [showBack, setShowBack] = useState(false);
  const [historySize, setHistorySize] = useState({ undo: 0, redo: 0 });
  const [sourcePath, setSourcePath] = useState("");
  const scrollRef = useRef<HTMLDivElement>(null);

  /* 查找 / 替换 */
  const [findOpen, setFindOpen] = useState(false);
  const [replaceMode, setReplaceMode] = useState(false);
  const [query, setQuery] = useState("");
  const [replacement, setReplacement] = useState("");
  const [scope, setScope] = useState<"dst" | "src" | "both">("dst");
  const [cursor, setCursor] = useState(0);

  /** segments 的同步镜像：异步流程（批量翻译）里要读到最新值 */
  const segRef = useRef<Segment[]>([]);
  /** 撤销 / 重做栈 */
  const history = useRef<{ undo: Segment[][]; redo: Segment[][]; key: string; at: number }>({
    undo: [],
    redo: [],
    key: "",
    at: 0,
  });

  const config = useConfig((s) => s.config);
  const setStatus = useUi((s) => s.setStatus);

  // 行高跟随界面字号：130% 时文本框更高，行高必须同步，否则内容会被压扁
  const rowHeight = Math.round((ROW_HEIGHT_BASE * (config.font_scale || 100)) / 100);

  const visible = useMemo(() => {
    if (filter === "all") return segments;
    return segments.filter((s) => s.status === filter);
  }, [segments, filter]);

  const staleCount = useMemo(() => segments.filter(isStale).length, [segments]);

  /** 命中的可见行位置（visible 下标）；范围跟随当前过滤视图，所见即所替换 */
  const matches = useMemo(() => {
    if (!findOpen || !query.trim()) return [] as number[];
    const rx = new RegExp(escapeRx(query), "i");
    const out: number[] = [];
    visible.forEach((seg, pos) => {
      if ((scope !== "dst" && rx.test(seg.src)) || (scope !== "src" && rx.test(seg.dst))) {
        out.push(pos);
      }
    });
    return out;
  }, [findOpen, query, scope, visible]);

  // 命中列表变化时把游标收回有效区间
  useEffect(() => {
    setCursor((c) => (matches.length ? c % matches.length : 0));
  }, [matches.length]);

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

  const syncHistorySize = useCallback(() => {
    setHistorySize({ undo: history.current.undo.length, redo: history.current.redo.length });
  }, []);

  const clearHistory = useCallback(() => {
    history.current = { undo: [], redo: [], key: "", at: 0 };
    syncHistorySize();
  }, [syncHistorySize]);

  /** 手动打一个撤销点：批量翻译这类连续变更只在开始前压一次栈 */
  const checkpoint = useCallback(() => {
    const h = history.current;
    h.undo.push(segRef.current);
    const limit = segRef.current.length > 1500 ? 10 : 60;
    if (h.undo.length > limit) h.undo.shift();
    h.redo.length = 0;
    h.key = "";
    h.at = 0;
    syncHistorySize();
  }, [syncHistorySize]);

  /**
   * 所有 segments 变更统一走这里：先算好新值（不放进 setState 回调，避免 StrictMode
   * 双跑），再同步镜像并记录撤销栈。merge 相同的连续输入会合并成一步。
   */
  const commit = useCallback(
    (
      updater: Segment[] | ((prev: Segment[]) => Segment[]),
      opts: { merge?: string; history?: boolean } = {},
    ) => {
      const prev = segRef.current;
      const next = typeof updater === "function" ? updater(prev) : updater;
      if (next === prev) return;
      const h = history.current;
      if (opts.history !== false) {
        const now = Date.now();
        const mergeable = !!opts.merge && h.key === opts.merge && now - h.at < MERGE_MS;
        if (!mergeable) {
          h.undo.push(prev);
          // 长文档每步都是一份全量快照，栈深收窄，别把内存吃满
          const limit = prev.length > 1500 ? 10 : 60;
          if (h.undo.length > limit) h.undo.shift();
          h.redo.length = 0;
        }
        h.key = opts.merge ?? "";
        h.at = now;
        syncHistorySize();
      }
      segRef.current = next;
      setSegments(next);
    },
    [syncHistorySize],
  );

  const undo = useCallback(() => {
    const h = history.current;
    const prev = h.undo.pop();
    if (!prev) {
      toast.info("没有可撤销的操作");
      return;
    }
    h.redo.push(segRef.current);
    h.key = "";
    h.at = 0;
    segRef.current = prev;
    setSegments(prev);
    syncHistorySize();
  }, [syncHistorySize]);

  const jumpTo = useCallback(
    (pos: number) => {
      virtualizer.scrollToIndex(pos, { align: "center" });
    },
    [virtualizer],
  );

  const step = (dir: 1 | -1) => {
    if (!matches.length) return;
    const next = (cursor + dir + matches.length) % matches.length;
    setCursor(next);
    jumpTo(matches[next]);
  };

  /** 替换全部：整批一个撤销点；命中行跟随当前过滤视图（与查找一致） */
  const replaceAll = () => {
    if (!matches.length) return;
    // test 用无 g 的正则（g 会推进 lastIndex），替换用 g 的
    const testRx = new RegExp(escapeRx(query), "i");
    const subRx = new RegExp(escapeRx(query), "gi");
    const targetIdx = new Set(matches.map((pos) => visible[pos].index));
    checkpoint();
    let changed = 0;
    commit((prev) =>
      prev.map((s) => {
        if (!targetIdx.has(s.index)) return s;
        const next = { ...s };
        let touched = false;
        if (scope !== "src" && testRx.test(s.dst)) {
          next.dst = s.dst.replace(subRx, () => replacement);
          // 与手改译文同一规则：确认这版译文对得上当前原文
          next.src_hash = hashSrc(next.src);
          next.stale = false;
          touched = true;
        }
        if (scope !== "dst" && testRx.test(s.src)) {
          next.src = s.src.replace(subRx, () => replacement);
          // 与手改原文同一规则：译文还在就算过期
          next.stale = !!next.dst.trim();
          touched = true;
        }
        if (touched) changed += 1;
        return touched ? next : s;
      }),
    );
    toast.success(EDITOR.replaced(changed));
  };

  const redo = useCallback(() => {
    const h = history.current;
    const next = h.redo.pop();
    if (!next) return;
    h.undo.push(segRef.current);
    h.key = "";
    h.at = 0;
    segRef.current = next;
    setSegments(next);
    syncHistorySize();
  }, [syncHistorySize]);

  // Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y / Ctrl+F 查找 / Ctrl+H 替换
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      const key = e.key.toLowerCase();
      if (key === "z") {
        e.preventDefault();
        if (e.shiftKey) redo();
        else undo();
      } else if (key === "y") {
        e.preventDefault();
        redo();
      } else if (key === "f") {
        e.preventDefault();
        setReplaceMode(false);
        setFindOpen(true);
      } else if (key === "h") {
        e.preventDefault();
        setReplaceMode(true);
        setFindOpen(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [redo, undo]);

  // 打开页面时恢复上次草稿
  useEffect(() => {
    let raw: string | null = null;
    try {
      raw = localStorage.getItem(DRAFT_KEY);
    } catch {
      return;
    }
    if (!raw) return;
    try {
      const draft = JSON.parse(raw) as {
        segments?: Segment[];
        bySentence?: boolean;
        sourcePath?: string;
      };
      if (!draft.segments?.length) return;
      const segs = stampSegments(draft.segments);
      segRef.current = segs;
      setSegments(segs);
      setBySentence(!!draft.bySentence);
      setSourcePath(draft.sourcePath ?? "");
      if (segs.some((s) => s.back)) setShowBack(true);
      setStatus(`已恢复上次草稿（${segs.length} 段）`, "ok");
    } catch {
      /* 草稿损坏就当没有 */
    }
  }, [setStatus]);

  // 编辑后延迟落草稿
  useEffect(() => {
    if (!segments.length) {
      try {
        localStorage.removeItem(DRAFT_KEY);
      } catch {
        /* 忽略 */
      }
      return;
    }
    const timer = setTimeout(() => {
      try {
        const text = JSON.stringify({ segments, bySentence, sourcePath });
        if (text.length > DRAFT_LIMIT) return;
        localStorage.setItem(DRAFT_KEY, text);
      } catch {
        /* 超配额就放弃，不打扰用户 */
      }
    }, 600);
    return () => clearTimeout(timer);
  }, [segments, bySentence, sourcePath]);

  const patchAt = useCallback(
    (index: number, patch: Partial<Segment>) => {
      const target = visible[index];
      if (!target) return;
      const field = patch.dst !== undefined ? "dst" : "src";
      commit(
        (prev) =>
          prev.map((s) => {
            if (s.index !== target.index) return s;
            const merged = { ...s, ...patch };
            if (patch.dst !== undefined) {
              // 手改译文 = 用户确认这版译文对得上当前原文，顺手刷新指纹
              merged.src_hash = hashSrc(merged.src);
              merged.stale = false;
            } else if (patch.src !== undefined) {
              // 改原文只重算本段指纹，译文还在就算过期
              merged.stale = !!merged.dst.trim() && merged.src_hash !== hashSrc(merged.src);
            }
            return merged;
          }),
        { merge: `edit:${target.index}:${field}` },
      );
    },
    [commit, visible],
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
      const segs = await ipc
        .editorSegment(res.src, res.dst, res.by_sentence)
        .then(stampSegments)
        .catch(() => []);
      clearHistory();
      commit(segs);
      setShowBack(segs.some((s) => s.back));
      setStatus(`已载入 ${segs.length} 段`, "ok");
    },
    [clearHistory, commit, setStatus],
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
  useFileDrop({
    onPaths: (paths) => {
      if (paths.length > 2) toast.info("一次最多配对两个文件，已取前两个");
      if (paths.length) void loadPaths(paths);
    },
    onHover: setDragging,
  });

  // 从批量页「校对」跳过来时，预载那一个文件（取走即清空，避免下次进页面又载一遍）
  const takeEditorPath = useNav((s) => s.takeEditorPath);
  useEffect(() => {
    const path = takeEditorPath();
    if (path) void loadPaths([path]);
  }, [loadPaths, takeEditorPath]);

  const resegment = async (sentence: boolean) => {
    if (!segments.length) {
      setBySentence(sentence);
      return;
    }
    const src = segments.map((s) => s.src).join("\n\n");
    const dst = segments.map((s) => s.dst).join("\n\n");
    const segs = await ipc
      .editorSegment(src, dst, sentence)
      .then(stampSegments)
      .catch(() => []);
    setBySentence(sentence);
    clearHistory();
    commit(segs);
    setStatus(`已按${sentence ? "句子" : "段落"}重新分段，共 ${segs.length} 段`, "ok");
  };

  /**
   * 反译的目标语言 = 顶部「源语言」。
   * 源语言选「自动检测」时不能直接拿它当目标语言（后端不认 auto，模型也会自由发挥），
   * 此时按原文内容推断一个具体语言。
   */
  const reverseTarget = useMemo(() => {
    if (config.from !== LANG.auto) return config.from;
    return guessLang(segments.slice(0, 5).map((s) => s.src).join("\n"));
  }, [config.from, segments]);

  /** 单段翻译入参：正译按顶部语言对，反译是「译文 → 原文语言」 */
  const reqFor = useCallback(
    (seg: Segment, reverse: boolean) => ({
      text: reverse ? seg.dst : seg.src,
      backend: config.backend as never,
      from: reverse ? config.to : config.from,
      to: reverse ? reverseTarget : config.to,
      // 自定义文本只是「附加要求」，方向由后端按 from/to 生成，反译也照样带上
      system: config.system,
      max_tokens: config.max_tokens,
      retry: config.retry,
    }),
    [config.backend, config.from, config.max_tokens, config.retry, config.system, config.to, reverseTarget],
  );

  const translateRange = async (reverse: boolean) => {
    // 正译挑「没译文 / 译文已过期」的段；反译的输入是译文，挑译文非空的段
    const targets = reverse ? segments.filter((s) => s.dst.trim()) : segments.filter(needsTranslate);
    if (!targets.length) {
      toast.info(reverse ? "没有可反译的段（译文列还是空的）" : "没有需要翻译的段");
      return;
    }
    if (reverse && config.to === reverseTarget) {
      toast.error(`反译目标语言与译文语言相同（都是${config.to}），请把顶部源语言改成具体语言`);
      return;
    }
    // 整批翻译作为一个可撤销步骤
    checkpoint();
    setBusy(true);
    setStatus(reverse ? "批量反译中…" : "批量正译中…", "busy");
    if (reverse) setShowBack(true);

    for (const seg of targets) {
      commit(
        (prev) => prev.map((s) => (s.index === seg.index ? { ...s, status: "running" } : s)),
        { history: false },
      );
      const out = await ipc
        .editorTranslateOne(reqFor(seg, reverse))
        .catch((e) => {
          commit(
            (prev) =>
              prev.map((s) =>
                s.index === seg.index ? { ...s, status: "error", message: String(e) } : s,
              ),
            { history: false },
          );
          return null;
        });
      if (out === null) continue;
      commit(
        (prev) =>
          prev.map((s) => {
            if (s.index !== seg.index) return s;
            if (reverse) return { ...s, back: out, message: "" };
            return {
              ...s,
              dst: out,
              status: "done",
              message: "",
              src_hash: hashSrc(s.src),
              stale: false,
            };
          }),
        // 整批只在开始前压一次栈，这里不再逐段记录
        { history: false },
      );
    }

    setBusy(false);
    setStatus(
      reverse ? `已把 ${targets.length} 段回译成${reverseTarget}` : "批量处理完成",
      "ok",
    );
  };

  const translateOne = async (seg: Segment, reverse: boolean) => {
    if (reverse && !seg.dst.trim()) {
      toast.info("译文为空，无法反译");
      return;
    }
    if (!reverse && !seg.src.trim()) {
      toast.info("原文为空，无法翻译");
      return;
    }
    if (reverse && config.to === reverseTarget) {
      toast.error(`反译目标语言与译文语言相同（都是${config.to}），请把顶部源语言改成具体语言`);
      return;
    }

    commit(
      (prev) => prev.map((s) => (s.index === seg.index ? { ...s, status: "running" } : s)),
      { history: false },
    );
    await ipc
      .editorTranslateOne(reqFor(seg, reverse))
      .then((out) => {
        commit((prev) =>
          prev.map((s) => {
            if (s.index !== seg.index) return s;
            if (reverse) return { ...s, back: out, message: "" };
            return {
              ...s,
              dst: out,
              status: "done",
              message: "",
              src_hash: hashSrc(s.src),
              stale: false,
            };
          }),
        );
        if (reverse) {
          setShowBack(true);
          setStatus(`已回译成${reverseTarget}（回译列）`, "ok");
        }
      })
      .catch((e) => {
        commit(
          (prev) =>
            prev.map((s) =>
              s.index === seg.index ? { ...s, status: "error", message: String(e) } : s,
            ),
          { history: false },
        );
        toast.error(String(e));
      });
  };

  const insertAfter = (seg: Segment) => {
    commit((prev) => {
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
    commit((prev) => prev.filter((s) => s.index !== seg.index).map((s, i) => ({ ...s, index: i })));
  };

  const exportFile = async () => {
    if (!segments.length) return;
    if (staleCount) toast.info(`注意：${staleCount} 段译文已过期（原文改过），导出前请复核`);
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

  const backCount = useMemo(() => segments.filter((s) => s.back).length, [segments]);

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
          <Button
            size="sm"
            variant="ghost"
            icon={<ListPlus className="size-3.5" />}
            title={EDITOR.addToBatchHint}
            disabled={!sourcePath}
            onClick={() => void addPathsToBatch([sourcePath])}
          >
            {EDITOR.addToBatch}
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
            title={staleCount ? `包含 ${staleCount} 段译文已过期` : undefined}
            disabled={busy || !segments.length}
            onClick={() => translateRange(false)}
          >
            {EDITOR.translateAll}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            title={`把译文回译成${reverseTarget}`}
            disabled={busy || !segments.some((s) => s.dst.trim())}
            onClick={() => translateRange(true)}
          >
            {EDITOR.reverseAll}
          </Button>

          <span className="mx-1 h-4 w-px bg-line" />

          <Button
            size="sm"
            variant="ghost"
            title={EDITOR.undo}
            icon={<Undo2 className="size-3.5" />}
            disabled={!historySize.undo}
            onClick={undo}
          />
          <Button
            size="sm"
            variant="ghost"
            title={EDITOR.redo}
            icon={<Redo2 className="size-3.5" />}
            disabled={!historySize.redo}
            onClick={redo}
          />
          <Button
            size="sm"
            variant="ghost"
            icon={<Search className="size-3.5" />}
            title={EDITOR.findHint}
            disabled={!segments.length}
            onClick={() => {
              setReplaceMode(false);
              setFindOpen((v) => !v);
            }}
          />
          <Button
            size="sm"
            variant="ghost"
            title={showBack ? EDITOR.hideBack : EDITOR.showBack}
            icon={showBack ? <EyeOff className="size-3.5" /> : <Eye className="size-3.5" />}
            disabled={!backCount && !showBack}
            onClick={() => setShowBack((v) => !v)}
          >
            {showBack ? EDITOR.hideBack : EDITOR.showBack}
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

        {findOpen ? (
          <div className="flex shrink-0 flex-wrap items-center gap-1.5 rounded-panel border border-line bg-bg-surface px-2 py-1.5">
            <Search className="size-3.5 shrink-0 text-fg-subtle" />
            <Input
              autoFocus
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setCursor(0);
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  step(e.shiftKey ? -1 : 1);
                } else if (e.key === "Escape") {
                  setFindOpen(false);
                }
              }}
              placeholder={EDITOR.findPlaceholder}
              className="h-6 w-56 text-tiny"
            />
            <Select
              compact
              className="w-[96px]"
              value={scope}
              onChange={(e) => {
                setScope(e.target.value as "dst" | "src" | "both");
                setCursor(0);
              }}
              options={[
                { value: "dst", label: EDITOR.scopeDst },
                { value: "src", label: EDITOR.scopeSrc },
                { value: "both", label: EDITOR.scopeBoth },
              ]}
            />
            <span className="min-w-[76px] text-micro text-fg-subtle">
              {matches.length
                ? EDITOR.matchPos(cursor + 1, matches.length)
                : query.trim()
                  ? EDITOR.noMatch
                  : ""}
            </span>
            <Button
              size="sm"
              variant="ghost"
              icon={<ArrowUp className="size-3.5" />}
              disabled={!matches.length}
              onClick={() => step(-1)}
            />
            <Button
              size="sm"
              variant="ghost"
              icon={<ArrowDown className="size-3.5" />}
              disabled={!matches.length}
              onClick={() => step(1)}
            />
            {replaceMode ? (
              <>
                <Input
                  value={replacement}
                  onChange={(e) => setReplacement(e.target.value)}
                  placeholder={EDITOR.replacePlaceholder}
                  className="h-6 w-56 text-tiny"
                />
                <Button size="sm" variant="secondary" disabled={!matches.length} onClick={replaceAll}>
                  {EDITOR.replaceAll}
                </Button>
              </>
            ) : null}
            <button
              type="button"
              onClick={() => setFindOpen(false)}
              title={COMMON.close}
              className="ml-auto rounded p-1 text-fg-subtle transition-colors duration-120 hover:bg-bg-elevated hover:text-fg"
            >
              <X className="size-3.5" />
            </button>
          </div>
        ) : null}

        <section className="relative flex min-h-0 flex-1 flex-col overflow-hidden rounded-panel border border-line bg-bg-surface">
          <div className="flex h-8 shrink-0 items-center gap-2 border-b border-line bg-bg-base/50 px-2">
            <div
              className={
                showBack
                  ? "grid flex-1 grid-cols-[52px_1fr_1fr_1fr_88px] text-tiny font-medium text-fg-subtle"
                  : "grid flex-1 grid-cols-[52px_1fr_1fr_88px] text-tiny font-medium text-fg-subtle"
              }
            >
              <div className="px-3">{EDITOR.colIndex}</div>
              <div className="border-l border-line/60 px-3">{EDITOR.colSource}</div>
              <div className="border-l border-line/60 px-3">{EDITOR.colTarget}</div>
              {showBack ? (
                <div className="border-l border-line/60 px-3">{EDITOR.colBack}</div>
              ) : null}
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
                        stale={isStale(seg)}
                        showBack={showBack}
                        highlight={matches.length > 0 && matches[cursor] === item.index}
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
