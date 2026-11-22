import { useEffect, useState } from "react";
import { Check, Copy, Plug } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { ipc } from "@/lib/ipc";
import { toast } from "@/components/ui/Toast";
import type { BridgeDoc } from "@/lib/types";

/** 设置 → Agent 接口：展示编译期嵌入的协议说明，一键复制给 agent 用。 */
export function AgentBridge() {
  const [data, setData] = useState<BridgeDoc | null>(null);
  const [copied, setCopied] = useState<"doc" | "launch" | null>(null);

  useEffect(() => {
    ipc.bridgeDoc().then(setData).catch((e) => toast.error(String(e)));
  }, []);

  const copy = async (kind: "doc" | "launch", text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(kind);
      toast.success("已复制到剪贴板");
      window.setTimeout(() => setCopied(null), 1500);
    } catch (e) {
      toast.error(`复制失败：${e}`);
    }
  };

  if (!data) {
    return <p className="text-tiny text-fg-subtle">读取中…</p>;
  }

  // 启动命令：把 exe 路径和开关拼成一行，用户直接粘给 agent
  const launch = `"${data.exe}" ${data.flag}`;

  return (
    <div className="flex max-w-[860px] flex-col gap-3">
      <section className="rounded-panel border border-line bg-bg-surface px-3.5 py-3">
        <header className="flex items-center gap-2">
          <Plug className="size-3.5 text-accent" />
          <h2 className="text-section text-fg">Agent 接口</h2>
        </header>
        <p className="mt-1 text-tiny leading-relaxed text-fg-muted">
          本程序可作为「翻译服务」被外部脚本调用：它只收发字符串，不读也不写文件。
          把下面的说明整段复制给 agent，它就知道该怎么拆段、怎么调用、怎么拼回。
        </p>

        <div className="mt-2.5 flex flex-col gap-2">
          <div>
            <div className="text-tiny text-fg-subtle">启动命令</div>
            <div className="mt-1 flex items-center gap-2">
              <code className="min-w-0 flex-1 overflow-x-auto whitespace-nowrap rounded-control border border-line bg-bg-base px-2 py-1.5 font-mono text-code text-fg-muted">
                {launch}
              </code>
              <Button
                size="sm"
                variant="secondary"
                icon={
                  copied === "launch" ? (
                    <Check className="size-3.5" />
                  ) : (
                    <Copy className="size-3.5" />
                  )
                }
                onClick={() => copy("launch", launch)}
              >
                复制
              </Button>
            </div>
            <p className="mt-1 text-tiny leading-relaxed text-fg-subtle">
              通过管道通信（stdin 写 JSON、stdout 读 JSON）。不需要先打开本程序，
              它会自己读配置并解密密钥；密钥不会出现在你的脚本里。
            </p>
          </div>

          <div className="flex items-center justify-between gap-2">
            <div className="text-tiny text-fg-subtle">协议说明</div>
            <Button
              size="sm"
              variant="secondary"
              icon={
                copied === "doc" ? (
                  <Check className="size-3.5" />
                ) : (
                  <Copy className="size-3.5" />
                )
              }
              onClick={() => copy("doc", data.doc)}
            >
              复制全文
            </Button>
          </div>
        </div>
      </section>

      <section className="rounded-panel border border-line bg-bg-surface">
        <header className="flex items-center gap-2 border-b border-line px-3.5 py-2">
          <h2 className="text-section text-fg">协议说明（BRIDGE.md）</h2>
        </header>
        <pre className="selectable max-h-[52vh] overflow-auto whitespace-pre-wrap px-3.5 py-3 font-mono text-code leading-relaxed text-fg-muted">
          {data.doc}
        </pre>
      </section>
    </div>
  );
}
