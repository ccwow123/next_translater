import {
  AlertTriangle,
  ArrowRight,
  ClipboardPaste,
  Copy,
  Eraser,
  FileDown,
  FileText,
  ListPlus,
  Loader2,
  Lock,
  StopCircle,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { BackendSelect, LangPair } from "@/components/BackendSelect";
import { PageHeader } from "@/components/PageHeader";
import { Button } from "@/components/ui/Button";
import { toast } from "@/components/ui/Toast";
import { onEvent, rafThrottle } from "@/lib/events";
import { useFileDrop } from "@/lib/useFileDrop";
import { ipc } from "@/lib/ipc";
import { CLIP, TRANSLATE } from "@/lib/strings";
import type { TranslateDonePayload } from "@/lib/types";
import { addPathsToBatch } from "@/store/batch";
import { useClipboard } from "@/store/clipboard";
import { useConfig } from "@/store/config";
import { useUi } from "@/store/ui";

export interface TranslatePageProps {
  hint: string;
}

interface ProgressEvt {
  job: number;
  done: number;
  total: number;
}
interface BlockEvt {
  job: number;
  index: number;
  text: string;
}

/** 单文件翻译：输入输出各占一半，中间是操作条 */
export function TranslatePage({ hint }: TranslatePageProps) {
  const inRef = useRef<HTMLTextAreaElement>(null);
  const outRef = useRef<HTMLTextAreaElement>(null);
  const bufRef = useRef<string[]>([]);
  const [busy, setBusy] = useState(false);
  /** 供剪贴板 effect 读最新值，又不把它放进依赖（否则翻译结束会误触发一次填入） */
  const busyRef = useRef(busy);
  busyRef.current = busy;
  const [job, setJob] = useState<number | null>(null);
  const [exportMode, setExportMode] = useState(false);
  const [chars, setChars] = useState(0);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [dragging, setDragging] = useState(false);
  /** 当前输入来自哪个文件，用于「加入批量」 */
  const [srcPath, setSrcPath] = useState("");

  const setStatus = useUi((s) => s.setStatus);
  const setProgress = useUi((s) => s.setProgress);
  const config = useConfig((s) => s.config);

  const paint = useCallback(() => {
    if (outRef.current) outRef.current.value = bufRef.current.join("\n");
  }, []);

  const flush = useRef(rafThrottle(paint)).current;

  /* ── 剪贴板自动填入 ─────────────────────────────────────────────
     只在 owner === "program" 时才动输入框；用户一旦自己敲过 / 粘过内容
     （onInput 或载入文件），owner 变成 "user"，剪贴板那边只挂胶囊提示。 */
  const watch = useConfig((s) => s.config.clipboard.watch);
  const clip = useClipboard();

  const fillFromClipboard = useCallback(() => {
    const s = useClipboard.getState();
    s.setOwner("program");
    if (inRef.current) {
      inRef.current.value = s.src;
      setChars(s.src.length);
    }
    setSrcPath("");
    bufRef.current = s.dst ? s.dst.split("\n") : [];
    paint();
    setWarnings([]);
  }, [paint]);

  // 新内容到达：程序填的内容可以被下一次复制替换
  useEffect(() => {
    // 手动翻译正在进行时不动输入框：否则会出现「新原文 + 旧译文」的错配画面
    if (busyRef.current) return;
    if (clip.owner !== "program" || !clip.src) return;
    if (inRef.current) {
      inRef.current.value = clip.src;
      setChars(clip.src.length);
    }
    setSrcPath("");
    bufRef.current = [];
    paint();
    setWarnings([]);
    // 有意只跟 seq：src 与 seq 在同一次 set 里更新，避免重复重填
  }, [clip.seq]);

  // 译文到达
  useEffect(() => {
    if (clip.owner !== "program" || !clip.dst) return;
    bufRef.current = clip.dst.split("\n");
    paint();
    setWarnings([]);
  }, [clip.dst, clip.owner, paint]);

  // 挂载时补一次：页面是 key={page} 强制重挂载的，切回来要还能看到结果
  useEffect(() => {
    const s = useClipboard.getState();
    if (s.owner !== "program" || !s.src) return;
    if (inRef.current && !inRef.current.value) {
      inRef.current.value = s.src;
      setChars(s.src.length);
    }
    if (s.dst) {
      bufRef.current = s.dst.split("\n");
      paint();
    }
  }, [paint]);

  const loadPath = useCallback(
    async (path: string) => {
      const file = await ipc.fileRead(path).catch((e) => {
        toast.error(`读取失败：${String(e)}`);
        return null;
      });
      if (!file) return;
      if (inRef.current) inRef.current.value = file.text;
      setChars(file.text.length);
      setSrcPath(file.path);
      // 载入文件也算「用户接管输入框」，剪贴板内容不该再把文件冲掉
      useClipboard.getState().setOwner("user");
      setStatus(`已载入 ${file.path.split(/[\\/]/).pop()}`, "ok");
    },
    [setStatus],
  );

  // 事件订阅
  useEffect(() => {
    const offProgress = onEvent<ProgressEvt>("translate://progress", (p) => {
      setProgress({ done: p.done, total: p.total });
    });
    const offBlock = onEvent<BlockEvt>("translate://block", (b) => {
      bufRef.current[b.index] = b.text;
      flush();
    });
    const offDone = onEvent<TranslateDonePayload>("translate://done", (d) => {
      bufRef.current = d.text.split("\n");
      paint();
      setWarnings(d.warnings);
      setBusy(false);
      setJob(null);
      setProgress(null);
      setStatus(d.warnings.length ? "翻译完成，但段落数不一致" : "翻译完成", d.warnings.length ? "error" : "ok");
    });
    const offError = onEvent<{ job: number; message: string }>("translate://error", (e) => {
      setBusy(false);
      setJob(null);
      setProgress(null);
      setStatus(e.message, "error");
      toast.error(e.message);
    });
    const offCancel = onEvent<{ job: number }>("translate://cancelled", () => {
      setBusy(false);
      setJob(null);
      setProgress(null);
      setStatus("已取消，进度已保存，可再次翻译续上", "idle");
    });

    return () => {
      offProgress();
      offBlock();
      offDone();
      offError();
      offCancel();
    };
  }, [paint, flush, setProgress, setStatus]);

  // 拖拽载入（一次只取第一个文件）
  useFileDrop({
    onPaths: (paths) => {
      if (paths[0]) void loadPath(paths[0]);
    },
    onHover: setDragging,
  });

  const start = useCallback(
    async (forceExport = false) => {
      if (busyRef.current) return;
      const text = inRef.current?.value ?? "";
      if (!text.trim()) {
        toast.error(TRANSLATE.emptyInput);
        return;
      }
      const wantExport = forceExport || exportMode;
      const exportPath = wantExport ? await ipc.pickSaveFile(`${TRANSLATE.saveAsDefault}`) : null;
      if (wantExport && !exportPath) return;

      bufRef.current = [];
      paint();
      setWarnings([]);
      setBusy(true);
      setProgress({ done: 0, total: 1 });
      setStatus("翻译中…", "busy");

      await ipc
        .translateStart({
          text,
          backend: config.backend as never,
          from: config.from,
          to: config.to,
          system: config.system,
          max_tokens: config.max_tokens,
          retry: config.retry,
          export_path: exportPath,
          resume: true,
        })
        .then((id) => setJob(id))
        .catch((e) => {
          setBusy(false);
          setProgress(null);
          setStatus(String(e), "error");
          toast.error(String(e));
        });
    },
    [config, exportMode, paint, setProgress, setStatus],
  );

  // Ctrl+Enter 翻译 / Ctrl+Shift+Enter 翻译并导出（exportMode 未勾选也能临时导一次）
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.key !== "Enter") return;
      e.preventDefault();
      void start(e.shiftKey);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [start]);

  const cancel = async () => {
    if (job === null) return;
    await ipc.translateCancel(job).catch((e) => console.error(e));
  };

  const copyOut = async () => {
    await navigator.clipboard.writeText(outRef.current?.value ?? "");
    toast.success("已复制译文");
  };

  const saveOut = async () => {
    const path = await ipc.pickSaveFile(TRANSLATE.saveAsDefault);
    if (!path) return;
    await ipc
      .fileWrite(path, outRef.current?.value ?? "")
      .then(() => {
        toast.success("已保存");
        setStatus(`已保存到 ${path}`, "ok");
      })
      .catch((e) => toast.error(String(e)));
  };

  return (
    <>
      <PageHeader title="翻译" hint={hint}>
        <BackendSelect />
        <LangPair />
      </PageHeader>

      <div className="flex min-h-0 flex-1 flex-col gap-2 p-3">
        <section className="relative flex min-h-0 flex-[1.1] flex-col overflow-hidden rounded-panel border border-line bg-bg-surface">
          <div className="flex h-9 shrink-0 items-center gap-1.5 border-b border-line px-2">
            <Button
              size="sm"
              variant="ghost"
              icon={<FileText className="size-3.5" />}
              onClick={async () => {
                const p = await ipc.pickOpenFile();
                if (p) await loadPath(p);
              }}
            >
              {TRANSLATE.loadFile}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              icon={<ListPlus className="size-3.5" />}
              title={TRANSLATE.addToBatchHint}
              disabled={!srcPath}
              onClick={() => void addPathsToBatch([srcPath])}
            >
              {TRANSLATE.addToBatch}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              icon={<Eraser className="size-3.5" />}
              onClick={() => {
                if (inRef.current) inRef.current.value = "";
                setChars(0);
                setSrcPath("");
                // 清空后重新允许剪贴板自动填入
                useClipboard.getState().setOwner("program");
              }}
            >
              {TRANSLATE.clear}
            </Button>

            <span className="ml-auto flex items-center gap-2">
              {watch && clip.owner === "user" && clip.src ? (
                <button
                  type="button"
                  onClick={fillFromClipboard}
                  title={CLIP.pillLocked}
                  className="flex items-center gap-1 rounded-full bg-bg-elevated px-2 py-0.5 text-micro text-fg-muted transition-colors duration-120 hover:bg-bg-hover hover:text-fg"
                >
                  <Lock className="size-3" strokeWidth={2} />
                  {CLIP.pillLocked}
                </button>
              ) : clip.running ? (
                <span className="flex items-center gap-1 rounded-full bg-accent/12 px-2 py-0.5 text-micro text-accent">
                  <Loader2 className="size-3 animate-spin" strokeWidth={2} />
                  {CLIP.pillRunning}
                </span>
              ) : watch && clip.owner === "program" && clip.src && (clip.skipped || clip.error) ? (
                <span className="flex items-center gap-1 rounded-full bg-bg-elevated px-2 py-0.5 text-micro text-fg-subtle">
                  <ClipboardPaste className="size-3" strokeWidth={2} />
                  {clip.error ? CLIP.pillFailed : CLIP.pillNew(clip.src.length)}
                </span>
              ) : null}

              <span className="font-mono text-micro text-fg-subtle">
                {chars} {TRANSLATE.chars}
              </span>
            </span>
          </div>
          <textarea
            ref={inRef}
            onInput={() => {
              setChars(inRef.current?.value.length ?? 0);
              // 用户自己动手了：锁定输入框，后续剪贴板内容只提示不覆盖
              useClipboard.getState().setOwner("user");
            }}
            spellCheck={false}
            placeholder={TRANSLATE.inputPlaceholder}
            className="min-h-0 w-full flex-1 resize-none bg-transparent px-3 py-2.5 text-body leading-[1.65] text-fg outline-none placeholder:text-fg-subtle"
          />
          {dragging ? (
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center rounded-panel border-2 border-dashed border-accent/60 bg-accent/8">
              <span className="text-tiny text-accent">{TRANSLATE.dragging}</span>
            </div>
          ) : null}
        </section>

        <div className="flex shrink-0 items-center gap-2 px-1">
          <Button
            variant="primary"
            icon={busy ? undefined : <ArrowRight className="size-3.5" />}
            loading={busy}
            title={TRANSLATE.runTitle}
            onClick={() => void start()}
          >
            {TRANSLATE.start}
          </Button>
          {busy ? (
            <Button variant="danger" icon={<StopCircle className="size-3.5" />} onClick={cancel}>
              {TRANSLATE.cancel}
            </Button>
          ) : null}

          <label
            className="ml-1 flex cursor-pointer items-center gap-1.5 text-tiny text-fg-muted"
            title={TRANSLATE.runExportTitle}
          >
            <input
              type="checkbox"
              checked={exportMode}
              onChange={(e) => setExportMode(e.target.checked)}
              className="size-3 accent-[rgb(var(--accent))]"
            />
            {TRANSLATE.exportOn}
          </label>

          <span className="ml-auto flex items-center gap-1.5">
            <span className="text-tiny text-fg-subtle">{TRANSLATE.resumeOn}</span>
            <Button size="sm" variant="ghost" icon={<Copy className="size-3.5" />} onClick={copyOut}>
              {TRANSLATE.copy}
            </Button>
          </span>
        </div>

        <section className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-panel border border-line bg-bg-surface">
          <div className="flex h-9 shrink-0 items-center gap-1.5 border-b border-line px-2">
            <span className="text-tiny font-medium text-fg-muted">译文</span>
            <span className="ml-auto">
              <Button size="sm" variant="ghost" icon={<FileDown className="size-3.5" />} onClick={saveOut}>
                {TRANSLATE.saveAs}
              </Button>
            </span>
          </div>
          <textarea
            ref={outRef}
            readOnly
            spellCheck={false}
            placeholder={TRANSLATE.outputPlaceholder}
            className="min-h-0 w-full flex-1 resize-none bg-transparent px-3 py-2.5 text-body leading-[1.65] text-fg outline-none placeholder:text-fg-subtle"
          />
          {warnings.length > 0 ? (
            <div className="flex shrink-0 items-start gap-2 border-t border-line bg-warn/8 px-3 py-2">
              <AlertTriangle className="mt-0.5 size-3.5 shrink-0 text-warn" />
              <div className="flex flex-col gap-0.5">
                {warnings.map((w) => (
                  <span key={w} className="text-tiny leading-relaxed text-warn">
                    {w}
                  </span>
                ))}
              </div>
            </div>
          ) : null}
        </section>
      </div>
    </>
  );
}
