import { PlugZap, RefreshCw } from "lucide-react";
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

function ModelRow({ backend, value }: { backend: string; value: string }) {
  const models = useConfig((s) => s.config.models[backend] ?? []);
  const patchProvider = useConfig((s) => s.patchProvider);

  const fetchModels = async () => {
    await ipc
      .modelsList(backend)
      .then((list) => {
        if (!list.length) {
          toast.info("该后端没有返回模型列表");
          return;
        }
        const cfg = useConfig.getState().config;
        useConfig.setState({
          config: { ...cfg, models: { ...cfg.models, [backend]: list } },
          dirty: true,
        });
        toast.success(`已获取 ${list.length} 个模型`);
      })
      .catch((e) => toast.error(String(e)));
  };

  const onPick = (v: string) => {
    if (backend === "siliconflow") patchProvider("siliconflow", { model: v });
    if (backend === "lmstudio") patchProvider("lmstudio", { model: v });
  };

  return (
    <div className="col-span-2 flex items-end gap-2">
      <div className="min-w-0 flex-1">
        {models.length > 0 ? (
          <Select
            label="模型"
            value={value}
            onChange={(e) => onPick(e.target.value)}
            options={models.map((m) => ({ value: m, label: m }))}
          />
        ) : (
          <Input
            label="模型"
            value={value}
            onChange={(e) => onPick(e.target.value)}
            placeholder="点右侧按钮拉取，或手填模型 id"
          />
        )}
      </div>
      <Button
        size="md"
        variant="secondary"
        icon={<RefreshCw className="size-3.5" />}
        onClick={fetchModels}
      >
        {SETTINGS.fetchModels}
      </Button>
    </div>
  );
}

export function Backends() {
  const p = useConfig((s) => s.config.providers);
  const patch = useConfig((s) => s.patchProvider);

  return (
    <div className="flex max-w-[720px] flex-col gap-2.5">
      <Card
        title={BACKEND.siliconflow}
        desc="OpenAI 兼容协议，默认地址可用；模型可自动拉取。"
        ready={!!p.siliconflow.api_key}
        footer={<TestButton backend="siliconflow" />}
      >
        <Input
          className="col-span-2"
          label="API Key"
          secret
          value={p.siliconflow.api_key}
          onChange={(e) => patch("siliconflow", { api_key: e.target.value })}
          placeholder="sk-..."
        />
        <Input
          className="col-span-2"
          label="接口地址"
          value={p.siliconflow.base_url}
          onChange={(e) => patch("siliconflow", { base_url: e.target.value })}
        />
        <ModelRow backend="siliconflow" value={p.siliconflow.model} />
      </Card>

      <Card
        title={BACKEND.lmstudio}
        desc="本地推理服务，默认端口 1234，不需要密钥。"
        ready={!!p.lmstudio.base_url}
        footer={<TestButton backend="lmstudio" />}
      >
        <Input
          className="col-span-2"
          label="接口地址"
          value={p.lmstudio.base_url}
          onChange={(e) => patch("lmstudio", { base_url: e.target.value })}
        />
        <ModelRow backend="lmstudio" value={p.lmstudio.model} />
      </Card>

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
