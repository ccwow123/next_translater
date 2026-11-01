import { Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Input } from "@/components/ui/Input";
import { toast } from "@/components/ui/Toast";
import { COMMON } from "@/lib/strings";
import type { CustomPlatform } from "@/lib/types";
import { cn } from "@/lib/utils";
import { useConfig } from "@/store/config";

const BLANK: CustomPlatform = { name: "", base_url: "", api_key: "", model: "" };

export function CustomPlatforms() {
  const platforms = useConfig((s) => s.config.custom_platforms);
  const patch = useConfig((s) => s.patch);
  const [editing, setEditing] = useState<{ index: number; data: CustomPlatform } | null>(null);
  const [error, setError] = useState("");

  const open = (index: number) => {
    setError("");
    setEditing({
      index,
      data: index < 0 ? { ...BLANK } : { ...platforms[index] },
    });
  };

  const commit = () => {
    if (!editing) return;
    const { index, data } = editing;
    const name = data.name.trim();
    if (!name) {
      setError("请填写平台名称");
      return;
    }
    if (!/^https?:\/\//.test(data.base_url.trim())) {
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
    patch({ custom_platforms: next });
    setEditing(null);
  };

  const remove = (index: number) => {
    const p = platforms[index];
    if (!window.confirm(COMMON.confirmDelete(p.name))) return;
    patch({ custom_platforms: platforms.filter((_, i) => i !== index) });
    toast.success("已删除");
  };

  return (
    <div className="flex max-w-[720px] flex-col gap-2.5">
      <div className="flex items-center gap-2">
        <p className="flex-1 text-tiny leading-relaxed text-fg-subtle">
          任意 OpenAI 兼容接口都可以加进来，会出现在顶部后端下拉的「自定义平台」分组里。
        </p>
        <Button size="sm" variant="primary" icon={<Plus className="size-3.5" />} onClick={() => open(-1)}>
          新增平台
        </Button>
      </div>

      {platforms.length === 0 ? (
        <div className="rounded-panel border border-dashed border-line bg-bg-surface/40 px-4 py-10 text-center">
          <p className="text-tiny text-fg-subtle">还没有自定义平台。点「新增平台」填一个 OpenAI 兼容地址即可。</p>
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
              <div className="truncate px-3 py-2 font-mono text-[11px] text-fg-muted">{p.base_url}</div>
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
        description="名称会出现在后端下拉里，不能与已有平台重复。"
        footer={
          <>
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
              onChange={(e) => setEditing({ ...editing, data: { ...editing.data, name: e.target.value } })}
              placeholder="例如 智谱"
            />
            <Input
              label="接口地址"
              value={editing.data.base_url}
              onChange={(e) =>
                setEditing({ ...editing, data: { ...editing.data, base_url: e.target.value } })
              }
              placeholder="https://open.bigmodel.cn/api/paas/v4"
            />
            <Input
              label="API Key"
              secret
              value={editing.data.api_key}
              onChange={(e) =>
                setEditing({ ...editing, data: { ...editing.data, api_key: e.target.value } })
              }
            />
            <Input
              label="模型"
              value={editing.data.model}
              onChange={(e) =>
                setEditing({ ...editing, data: { ...editing.data, model: e.target.value } })
              }
              placeholder="glm-4.5-air"
            />
            {error ? <p className="text-tiny text-danger">{error}</p> : null}
          </div>
        ) : null}
      </Dialog>
    </div>
  );
}
