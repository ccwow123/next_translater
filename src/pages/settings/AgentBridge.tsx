import { useEffect, useState } from "react";
import { Check, ChevronDown, ChevronRight, Copy, Plug, Sparkles } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { ipc } from "@/lib/ipc";
import { toast } from "@/components/ui/Toast";
import type { BridgeDoc } from "@/lib/types";

/** 设置 → Agent 接口：主推 MCP 一键接入，脚本调用说明折叠保留。 */
export function AgentBridge() {
  const [data, setData] = useState<BridgeDoc | null>(null);
  const [copied, setCopied] = useState<"mcp" | "launch" | "doc" | null>(null);
  const [docOpen, setDocOpen] = useState(false);

  useEffect(() => {
    ipc.bridgeDoc().then(setData).catch((e) => toast.error(String(e)));
  }, []);

  const copy = async (kind: "mcp" | "launch" | "doc", text: string) => {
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

  // 脚本模式的启动命令：exe 路径 + --bridge 开关
  const launch = `"${data.exe}" ${data.flag}`;

  return (
    <div className="flex max-w-[860px] flex-col gap-3">
      {/* MCP 接入：主推，复制配置即可 */}
      <section className="rounded-panel border border-accent/30 bg-bg-surface px-3.5 py-3">
        <header className="flex items-center gap-2">
          <Sparkles className="size-3.5 text-accent" />
          <h2 className="text-section text-fg">MCP 接入（推荐）</h2>
        </header>
        <p className="mt-1 text-tiny leading-relaxed text-fg-muted">
          让 AI 助手直接调用翻译。复制下面的配置，粘贴到助手的 MCP 配置文件，
          重启助手后即可直接用说话的方式翻译——不用写代码、不用传密钥。
        </p>

        <div className="mt-2.5">
          <div className="text-tiny text-fg-subtle">MCP 配置</div>
          <div className="mt-1 flex items-start gap-2">
            <pre className="min-w-0 flex-1 selectable overflow-x-auto whitespace-pre rounded-control border border-line bg-bg-base px-2 py-1.5 font-mono text-code leading-relaxed text-fg-muted">
              {data.mcp_config}
            </pre>
            <Button
              size="sm"
              variant="secondary"
              icon={
                copied === "mcp" ? (
                  <Check className="size-3.5" />
                ) : (
                  <Copy className="size-3.5" />
                )
              }
              onClick={() => copy("mcp", data.mcp_config)}
            >
              复制
            </Button>
          </div>
          <p className="mt-1 text-tiny leading-relaxed text-fg-subtle">
            路径已自动填好。若助手的配置里已有 mcpServers，把其中的 next-translater 一项合并进去即可。
          </p>
        </div>
      </section>

      {/* 脚本调用：保留原启动命令，明确这是给写程序用的 */}
      <section className="rounded-panel border border-line bg-bg-surface px-3.5 py-3">
        <header className="flex items-center gap-2">
          <Plug className="size-3.5 text-accent" />
          <h2 className="text-section text-fg">脚本调用（--bridge）</h2>
        </header>
        <p className="mt-1 text-tiny leading-relaxed text-fg-muted">
          自己写程序调用时才需要：通过管道收发 JSON，程序只翻字符串，不读也不写文件。
        </p>

        <div className="mt-2.5">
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
        </div>
      </section>

      {/* 原协议说明：默认折叠，展开后才渲染长文本 */}
      <section className="rounded-panel border border-line bg-bg-surface">
        <header className="flex items-center justify-between gap-2 border-b border-line px-3.5 py-2">
          <button
            type="button"
            onClick={() => setDocOpen((v) => !v)}
            className="flex min-w-0 items-center gap-1.5 text-left text-section text-fg transition-colors duration-120 hover:text-accent"
          >
            {docOpen ? (
              <ChevronDown className="size-3.5 shrink-0 text-fg-subtle" />
            ) : (
              <ChevronRight className="size-3.5 shrink-0 text-fg-subtle" />
            )}
            <span>脚本调用协议（BRIDGE.md）</span>
          </button>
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
        </header>
        {docOpen ? (
          <pre className="selectable max-h-[52vh] overflow-auto whitespace-pre-wrap px-3.5 py-3 font-mono text-code leading-relaxed text-fg-muted">
            {data.doc}
          </pre>
        ) : null}
      </section>
    </div>
  );
}
