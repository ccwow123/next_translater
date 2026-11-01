import { PlugZap } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { toast } from "@/components/ui/Toast";
import { ipc } from "@/lib/ipc";
import { BACKEND, SETTINGS } from "@/lib/strings";
import { cn } from "@/lib/utils";
import { useConfig } from "@/store/config";

function Card({
  title,
  desc,
  ready,
  children,
  footer,
}: {
  title: string;
  desc: string;
  ready: boolean;
  children: ReactNode;
  footer?: ReactNode;
}) {
  return (
    <section className="rounded-panel border border-line bg-bg-surface p-3.5">
      <header className="mb-3 flex items-start gap-2">
        <span
          className={cn(
            "mt-1.5 size-1.5 shrink-0 rounded-full",
            ready ? "bg-success" : "bg-fg-subtle/50",
          )}
        />
        <div className="min-w-0 flex-1">
          <h3 className="text-section text-fg">{title}</h3>
          <p className="mt-0.5 text-tiny leading-relaxed text-fg-subtle">{desc}</p>
        </div>
        {footer}
      </header>
      <div className="grid grid-cols-2 gap-2.5">{children}</div>
    </section>
  );
}

/** 测试连接：按钮内联 loading，成功显示延迟 */
function TestButton({ backend }: { backend: string }) {
  const run = async () => {
    await ipc
      .connectionTest(backend)
      .then((r) => {
        if (r.ok) toast.success(`${r.message}（${r.latency_ms} ms）`);
        else toast.error(r.message);
      })
      .catch((e) => toast.error(String(e)));
  };

  return (
    <Button size="sm" variant="secondary" icon={<PlugZap className="size-3.5" />} onClick={run}>
      {SETTINGS.testConnection}
    </Button>
  );
}

/** 大模型后端已整体并入「OpenAI 平台」，这里只留一条去那边配置的引导 */
function PlatformHint() {
  const count = useConfig((s) => s.config.custom_platforms.length);

  return (
    <section className="rounded-panel border border-line bg-bg-surface p-3.5">
      <header className="flex items-start gap-2">
        <span
          className={cn(
            "mt-1.5 size-1.5 shrink-0 rounded-full",
            count > 0 ? "bg-success" : "bg-fg-subtle/50",
          )}
        />
        <div className="min-w-0 flex-1">
          <h3 className="text-section text-fg">大模型后端已并入「{SETTINGS.platforms}」</h3>
          <p className="mt-0.5 text-tiny leading-relaxed text-fg-subtle">
            硅基流动、LM Studio 本地，以及 DeepSeek、智谱、通义千问等任何 OpenAI 兼容服务，
            统一在左侧「{SETTINGS.platforms}」里新增，可以直接测试连接并拉取模型列表。
          </p>
          <p className="mt-1 text-tiny text-fg-muted">
            {count > 0 ? `当前已有 ${count} 个平台。` : "目前还没有平台，去左侧新增一个就能用。"}
          </p>
        </div>
      </header>
    </section>
  );
}

export function Backends() {
  const p = useConfig((s) => s.config.providers);
  const patch = useConfig((s) => s.patchProvider);

  return (
    <div className="flex max-w-[720px] flex-col gap-2.5">
      <PlatformHint />

      <Card
        title={BACKEND.baidu}
        desc="llm 走大模型接口，general 走通用翻译接口；两种都需要 APPID。"
        ready={!!p.baidu.appid && !!p.baidu.secret}
        footer={<TestButton backend="baidu" />}
      >
        <Input
          label="APPID"
          value={p.baidu.appid}
          onChange={(e) => patch("baidu", { appid: e.target.value })}
        />
        <Select
          label="接口模式"
          value={p.baidu.mode}
          onChange={(e) => patch("baidu", { mode: e.target.value as "llm" | "general" })}
          options={[
            { value: "llm", label: "llm（大模型）" },
            { value: "general", label: "general（通用翻译）" },
          ]}
        />
        <Input
          className="col-span-2"
          label="密钥"
          secret
          value={p.baidu.secret}
          onChange={(e) => patch("baidu", { secret: e.target.value })}
        />
      </Card>

      <Card
        title={BACKEND.tencent}
        desc="TC3-HMAC-SHA256 签名，按地域调用，日文用 jp。"
        ready={!!p.tencent.secret_id && !!p.tencent.secret_key}
        footer={<TestButton backend="tencent" />}
      >
        <Input
          label="SecretId"
          value={p.tencent.secret_id}
          onChange={(e) => patch("tencent", { secret_id: e.target.value })}
        />
        <Input
          label="地域"
          value={p.tencent.region}
          onChange={(e) => patch("tencent", { region: e.target.value })}
          placeholder="ap-guangzhou"
        />
        <Input
          className="col-span-2"
          label="SecretKey"
          secret
          value={p.tencent.secret_key}
          onChange={(e) => patch("tencent", { secret_key: e.target.value })}
        />
      </Card>

      <Card
        title={BACKEND.alicloud}
        desc="RPC 签名（HMAC-SHA1），单次上限 3000 字，超出自动分段。"
        ready={!!p.alicloud.access_key_id && !!p.alicloud.access_key_secret}
        footer={<TestButton backend="alicloud" />}
      >
        <Input
          className="col-span-2"
          label="AccessKeyId"
          value={p.alicloud.access_key_id}
          onChange={(e) => patch("alicloud", { access_key_id: e.target.value })}
        />
        <Input
          className="col-span-2"
          label="AccessKeySecret"
          secret
          value={p.alicloud.access_key_secret}
          onChange={(e) => patch("alicloud", { access_key_secret: e.target.value })}
        />
      </Card>

      <Card
        title={BACKEND.caiyun}
        desc="彩云小译，主要面向译入中文；单次上限 2000 字。"
        ready={!!p.caiyun.token}
        footer={<TestButton backend="caiyun" />}
      >
        <Input
          className="col-span-2"
          label="Token"
          secret
          value={p.caiyun.token}
          onChange={(e) => patch("caiyun", { token: e.target.value })}
        />
      </Card>
    </div>
  );
}
