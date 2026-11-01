import { PlugZap, Plus, RefreshCw, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { Select } from "@/components/ui/Select";
import { toast } from "@/components/ui/Toast";
import { ipc } from "@/lib/ipc";
import { COMMON, SETTINGS } from "@/lib/strings";
import type { CustomPlatform } from "@/lib/types";
import { cn } from "@/lib/utils";
import { useConfig } from "@/store/config";

const BLANK: CustomPlatform = { name: "", base_url: "", api_key: "", model: "" };

const isUrl = (v: string) => /^https?:\/\//.test(v);

export function CustomPlatforms() {
  const platforms = useConfig((s) => s.config.custom_platforms);
  const storedModels = useConfig((s) => s.config.models);
  const patch = useConfig((s) => s.patch);
  const [editing, setEditing] = useState<{ index: number; data: CustomPlatform } | null>(null);
  const [error, setError] = useState("");
  /** 当前弹窗可选的模型列表，保存时写回 config.models 的 custom:<名称> */
  const [models, setModels] = useState<string[]>([]);
  const [busy, setBusy] = useState<"test" | "fetch" | null>(null);

  const open = (index: number) => {
    setError("");
    setBusy(null);
    const data = index < 0 ? { ...BLANK } : { ...platforms[index] };
    setModels(index < 0 ? [] : (storedModels[`custom:${data.name}`] ?? []));
    setEditing({ index, data });
  };

  /** 用弹窗里当前填的地址与密钥探活；fetch 模式顺带把模型灌进下拉 */
  const probe = async (mode: "test" | "fetch") => {
    if (!editing || busy) return;
    const baseUrl = editing.data.base_url.trim();
    if (!isUrl(baseUrl)) {
      setError("接口地址需以 http:// 或 https:// 开头");
      return;
    }
    setError("");
    setBusy(mode);
    try {
      const r = await ipc.openaiProbe(baseUrl, editing.data.api_key.trim());
      if (!r.ok) {
        toast.error(r.message);
        return;
      }
      setModels(r.models);
      if (mode === "test") {
        toast.success(`${r.message}（${r.latency_ms} ms）`);
        return;
      }
      toast.success(`已获取 ${r.models.length} 个模型`);
      setEditing((cur) =>
        cur && !cur.data.model ? { ...cur, data: { ...cur.data, model: r.models[0] } } : cur,
      );
    } catch (e) {
      toast.error(String(e));
    } finally {
      setBusy(null);
    }
  };

  /** 改字段；地址或密钥一变，之前拉到的模型列表就作废 */
  const update = (p: Partial<CustomPlatform>) => {
    setEditing((cur) => (cur ? { ...cur, data: { ...cur.data, ...p } } : cur));
    if (p.base_url !== undefined || p.api_key !== undefined) setModels([]);
  };

  const commit = () => {
    if (!editing) return;
    const { index, data } = editing;
    const name = data.name.trim();
    if (!name) {
      setError("请填写平台名称");
      return;
    }
    if (!isUrl(data.base_url.trim())) {
      setError("接口地址需以 http:// 或 https:// 开头");
      return;
    }
    const dup = platforms.some((p, i) => i !== index && p.name === name);
    if (dup) {
      setError(COMMON.nameDuplicate);
      return;
    }
    const next = [...platforms];
    const value = { ...data, name, base_url: data.base_url.trim(), model: data.model.trim() };
    if (index < 0) next.push(value);
    else next[index] = value;

    // 模型列表跟着平台名走：改名时顺手清掉旧键，避免残留
    const nextModels = { ...storedModels };
    const prevName = index >= 0 ? platforms[index].name : "";
    if (prevName && prevName !== name) delete nextModels[`custom:${prevName}`];
    if (models.length > 0) nextModels[`custom:${name}`] = models;
    else delete nextModels[`custom:${name}`];

    patch({ custom_platforms: next, models: nextModels });
    setEditing(null);
  };

  const remove = (index: number) => {
    const p = platforms[index];
    if (!window.confirm(COMMON.confirmDelete(p.name))) return;
    const nextModels = { ...storedModels };
    delete nextModels[`custom:${p.name}`];
    patch({ custom_platforms: platforms.filter((_, i) => i !== index), models: nextModels });
    toast.success("已删除");
  };

  /** 已拉到的模型；原来手填的模型不在列表里时补进去，避免下拉显示空白 */
  const modelOptions =
    models.length > 0 && editing
      ? models.includes(editing.data.model) || !editing.data.model
        ? models
        : [...models, editing.data.model]
      : [];

  return (
    <div className="flex max-w-[720px] flex-col gap-2.5">
      <div className="flex items-center gap-2">
        <p className="flex-1 text-tiny leading-relaxed text-fg-subtle">
          任意 OpenAI 兼容接口都可以加进来，会出现在顶部后端下拉的「OpenAI 平台」分组里；
          原来「翻译后端」里的硅基流动 / LM Studio 若配置过，已自动迁移到这里。
        </p>
        <Button size="sm" variant="primary" icon={<Plus className="size-3.5" />} onClick={() => open(-1)}>
          新增平台
        </Button>
      </div>

      {platforms.length === 0 ? (
        <div className="rounded-panel border border-dashed border-line bg-bg-surface/40 px-4 py-10 text-center">
          <p className="text-tiny text-fg-subtle">还没有 OpenAI 平台。点「新增平台」填一个 OpenAI 兼容地址即可。</p>
        </div>
      ) : (
        <div className="overflow-hidden rounded-panel border border-line">
          <div className="grid grid-cols-[1.1fr_1.6fr_1fr_1.1fr_64px] border-b border-line bg-bg-base/50 text-tiny font-medium text-fg-subtle">
            {["名称", "接口地址", "模型", "密钥", "操作"].map((h) => (
              <div key={h} className="px-3 py-1.5">
                {h}
              </div>
            ))}
          </div>
          {platforms.map((p, i) => (
            <div
              key={p.name}
              className={cn(
                "grid grid-cols-[1.1fr_1.6fr_1fr_1.1fr_64px] items-center text-tiny",
                i !== platforms.length - 1 && "border-b border-line",
                "hover:bg-bg-hover/40",
              )}
            >
              <button
                type="button"
                onClick={() => open(i)}
                className="truncate px-3 py-2 text-left text-fg hover:text-accent"
              >
                {p.name}
              </button>
              <div className="truncate px-3 py-2 font-mono text-micro text-fg-muted">{p.base_url}</div>
              <div className="truncate px-3 py-2 text-fg-muted">{p.model || "—"}</div>
              <div className="px-3 py-2">
                <span className={p.api_key ? "text-success" : "text-fg-subtle"}>
                  {p.api_key ? "已设置" : "未设置"}
                </span>
              </div>
              <div className="flex items-center gap-0.5 px-2">
                <button
                  type="button"
                  onClick={() => remove(i)}
                  className="rounded p-1 text-fg-subtle transition-colors duration-120 hover:bg-danger/12 hover:text-danger"
                  title={COMMON.delete}
                >
                  <Trash2 className="size-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      <Dialog
        open={editing !== null}
        onClose={() => setEditing(null)}
        title={editing && editing.index >= 0 ? "编辑平台" : "新增平台"}
        description="名称会出现在后端下拉里，不能与已有平台重复。填好地址和密钥后可直接测试连接并拉取可用模型。"
        footer={
          <>
            <Button
              size="sm"
              variant="secondary"
              className="mr-auto"
              icon={<PlugZap className="size-3.5" />}
              loading={busy === "test"}
              disabled={busy !== null}
              onClick={() => void probe("test")}
            >
              {busy === "test" ? SETTINGS.testing : SETTINGS.testConnection}
            </Button>
            <Button size="sm" variant="ghost" onClick={() => setEditing(null)}>
              {COMMON.cancel}
            </Button>
            <Button size="sm" variant="primary" onClick={commit}>
              {COMMON.save}
            </Button>
          </>
        }
      >
        {editing ? (
          <div className="flex flex-col gap-2.5">
            <Input
              label="名称"
              value={editing.data.name}
              onChange={(e) => update({ name: e.target.value })}
              placeholder="例如 DeepSeek"
            />
            <Input
              label="接口地址"
              value={editing.data.base_url}
              onChange={(e) => update({ base_url: e.target.value })}
              placeholder="https://open.bigmodel.cn/api/paas/v4"
            />
            <Input
              label="API Key"
              secret
              value={editing.data.api_key}
              onChange={(e) => update({ api_key: e.target.value })}
              hint="本地的 OpenAI 兼容服务（如 LM Studio）可以留空。"
            />
            <div className="flex items-end gap-2">
              <div className="min-w-0 flex-1">
                {modelOptions.length > 0 ? (
                  <Select
                    label="模型"
                    placeholder="选择一个模型"
                    value={editing.data.model}
                    onChange={(e) => update({ model: e.target.value })}
                    options={modelOptions.map((m) => ({ value: m, label: m }))}
                  />
                ) : (
                  <Input
                    label="模型"
                    value={editing.data.model}
                    onChange={(e) => update({ model: e.target.value })}
                    placeholder="点「获取模型」拉取，或手填模型 id"
                  />
                )}
              </div>
              <Button
                size="md"
                variant="secondary"
                icon={<RefreshCw className="size-3.5" />}
                loading={busy === "fetch"}
                disabled={busy !== null}
                onClick={() => void probe("fetch")}
              >
                {busy === "fetch" ? SETTINGS.fetching : SETTINGS.fetchModels}
              </Button>
            </div>
            {error ? <p className="text-tiny text-danger">{error}</p> : null}
          </div>
        ) : null}
      </Dialog>
    </div>
  );
}
