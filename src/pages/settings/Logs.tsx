import { ArrowDownToLine, Copy, FolderOpen, Lock, RefreshCw, Unlock } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Button, IconButton } from "@/components/ui/Button";
import { Tabs } from "@/components/ui/Tabs";
import { toast } from "@/components/ui/Toast";
import { onEvent } from "@/lib/events";
import { ipc } from "@/lib/ipc";
import { COMMON, SETTINGS } from "@/lib/strings";
import type { LogLine } from "@/lib/types";
import { cn } from "@/lib/utils";

const LEVELS = ["all", "INFO", "WARN", "ERROR"] as const;

const LEVEL_TONE: Record<string, string> = {
  INFO: "text-accent",
  WARN: "text-warn",
  ERROR: "text-danger",
  DEBUG: "text-fg-subtle",
};

export function Logs() {
  const [lines, setLines] = useState<LogLine[]>([]);
  const [level, setLevel] = useState<string>("all");
  const [locked, setLocked] = useState(true);
  const boxRef = useRef<HTMLDivElement>(null);

  const reload = useCallback(async () => {
    await ipc
      .logsTail(800)
      .then((list) => setLines(list))
      .catch((e) => toast.error(String(e)));
  }, []);

  useEffect(() => {
    void reload();
    const off = onEvent<LogLine>("log://line", (line) => {
      setLines((prev) => [...prev.slice(-799), line]);
    });
    return off;
  }, [reload]);

  const visible = level === "all" ? lines : lines.filter((l) => l.level === level);

  useEffect(() => {
    if (!locked || !boxRef.current) return;
    boxRef.current.scrollTop = boxRef.current.scrollHeight;
  }, [visible.length, locked]);

  const copyAll = async () => {
    const text = visible.map((l) => `[${l.ts}] ${l.level} ${l.message}`).join("\n");
    await navigator.clipboard.writeText(text);
    toast.success("已复制当前日志");
  };

  return (
    <div className="flex h-full min-h-0 max-w-[900px] flex-col gap-2">
      <div className="flex shrink-0 items-center gap-1.5">
        <Tabs
          value={level}
          onChange={setLevel}
          items={LEVELS.map((l) => ({ value: l, label: l === "all" ? SETTINGS.levelAll : l }))}
        />
        <span className="ml-auto flex items-center gap-1.5">
          <Button size="sm" variant="ghost" icon={<RefreshCw className="size-3.5" />} onClick={reload}>
            {SETTINGS.reload}
          </Button>
          <Button size="sm" variant="ghost" icon={<Copy className="size-3.5" />} onClick={copyAll}>
            {COMMON.copy}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            icon={<FolderOpen className="size-3.5" />}
            onClick={() => void ipc.logsOpenDir().catch((e) => toast.error(String(e)))}
          >
            {SETTINGS.openLogDir}
          </Button>
          <IconButton
            title={locked ? "已锁定滚动到底部" : "解锁滚动"}
            onClick={() => setLocked((v) => !v)}
          >
            {locked ? <Lock className="size-3.5" /> : <Unlock className="size-3.5" />}
          </IconButton>
        </span>
      </div>

      <div
        ref={boxRef}
        onWheel={() => locked && setLocked(false)}
        className="min-h-0 flex-1 overflow-auto rounded-panel border border-line bg-bg-base px-3 py-2 font-mono text-code selectable"
      >
        {visible.length === 0 ? (
          <p className="py-6 text-center text-tiny text-fg-subtle">暂无日志</p>
        ) : (
          visible.map((l, i) => (
            <div key={`${l.ts}-${i}`} className="flex gap-2 py-[1px] leading-[1.55]">
              <span className="shrink-0 text-fg-subtle/70">{l.ts}</span>
              <span className={cn("w-10 shrink-0 font-medium", LEVEL_TONE[l.level] ?? "text-fg-muted")}>
                {l.level}
              </span>
              <span className="min-w-0 whitespace-pre-wrap break-all text-fg-muted">{l.message}</span>
            </div>
          ))
        )}
      </div>

      <p className="flex shrink-0 items-center gap-1.5 text-tiny text-fg-subtle">
        <ArrowDownToLine className="size-3" />
        仅记录后端名、状态码、耗时与块序号，不记录密钥与请求正文。
      </p>
    </div>
  );
}
