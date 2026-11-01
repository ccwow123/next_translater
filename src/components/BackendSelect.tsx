import { Select } from "@/components/ui/Select";
import { BACKEND, LANG } from "@/lib/strings";
import type { BackendId } from "@/lib/types";
import { useConfig } from "@/store/config";

const LLM = ["siliconflow", "lmstudio"] as const;
const API = ["baidu", "tencent", "alicloud", "caiyun"] as const;

export interface BackendSelectProps {
  compact?: boolean;
  className?: string;
}

/** 全局后端下拉：LLM 组 + 专用 API 组 + 用户自定义平台组 */
export function BackendSelect({ compact = true, className }: BackendSelectProps) {
  const backend = useConfig((s) => s.config.backend);
  const platforms = useConfig((s) => s.config.custom_platforms);
  const patch = useConfig((s) => s.patch);

  const label = (id: string) => BACKEND[id as keyof typeof BACKEND] ?? id;

  return (
    <Select
      compact={compact}
      className={className}
      value={backend}
      onChange={(e) => patch({ backend: e.target.value as BackendId })}
      groups={[
        { label: BACKEND.groupLlm, options: LLM.map((id) => ({ value: id, label: label(id) })) },
        { label: BACKEND.groupApi, options: API.map((id) => ({ value: id, label: label(id) })) },
        ...(platforms.length > 0
          ? [
              {
                label: "── 自定义平台 ──",
                options: platforms.map((p) => ({
                  value: `custom:${p.name}`,
                  label: BACKEND.customPrefix + p.name,
                })),
              },
            ]
          : []),
      ]}
    />
  );
}

export interface LangPairProps {
  compact?: boolean;
}

/** 源语言 / 目标语言 + 交换按钮 */
export function LangPair({ compact = true }: LangPairProps) {
  const from = useConfig((s) => s.config.from);
  const to = useConfig((s) => s.config.to);
  const patch = useConfig((s) => s.patch);

  const swap = () => {
    // 「自动检测」不能作为目标语言，交换时退回到中文
    const nextFrom = to;
    const nextTo = from === LANG.auto ? "中文" : from;
    patch({ from: nextFrom, to: nextTo });
  };

  return (
    <div className="flex items-center gap-1.5">
      <Select
        compact={compact}
        className="w-[104px]"
        value={from}
        onChange={(e) => patch({ from: e.target.value })}
        options={LANG.sourceOptions.map((l) => ({ value: l, label: l }))}
      />
      <button
        type="button"
        onClick={swap}
        title="交换源/目标语言"
        className="flex size-7 items-center justify-center rounded-control border border-line text-fg-subtle transition-colors duration-120 hover:border-line-strong hover:text-fg"
      >
        <svg viewBox="0 0 16 16" className="size-3.5" fill="none" stroke="currentColor" strokeWidth="1.6">
          <path d="M3 6h9m0 0-2.5-2.5M12 6 9.5 8.5" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M13 10H4m0 0 2.5-2.5M4 10l2.5 2.5" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </button>
      <Select
        compact={compact}
        className="w-[104px]"
        value={to}
        onChange={(e) => patch({ to: e.target.value })}
        options={LANG.options.map((l) => ({ value: l, label: l }))}
      />
    </div>
  );
}
