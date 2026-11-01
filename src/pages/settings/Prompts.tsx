import { Eraser } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { Textarea } from "@/components/ui/Textarea";
import { SETTINGS } from "@/lib/strings";
import { useConfig } from "@/store/config";

/**
 * 占位示例：只描述风格与约束，不写语言方向。
 * 角色句和要求由程序按当前语言对动态生成，这里的内容只会追加在后面。
 */
const EXAMPLE_EXTRA =
  "术语按项目 glossary 统一；人名首次出现时保留原文。\n" +
  "语气正式，不添加原文没有的过渡句。\n" +
  "可用 {from} / {to} 引用当前方向，例如：本段按 {from} → {to} 处理。";

export function Prompts() {
  const system = useConfig((s) => s.config.system);
  const maxTokens = useConfig((s) => s.config.max_tokens);
  const retry = useConfig((s) => s.config.retry);
  const parallel = useConfig((s) => s.config.parallel);
  const patch = useConfig((s) => s.patch);

  return (
    <div className="flex max-w-[720px] flex-col gap-4">
      <section className="flex flex-col gap-2">
        <div className="flex items-center gap-2">
          <h2 className="text-section text-fg">{SETTINGS.systemPrompt}</h2>
          <Button
            size="sm"
            variant="ghost"
            className="ml-auto"
            icon={<Eraser className="size-3.5" />}
            disabled={!system}
            onClick={() => patch({ system: "" })}
          >
            {SETTINGS.resetPrompt}
          </Button>
        </div>
        <Textarea
          rows={10}
          value={system}
          placeholder={EXAMPLE_EXTRA}
          onChange={(e) => patch({ system: e.target.value })}
          className="min-h-[180px]"
        />
        <p className="text-tiny text-fg-subtle">
          {SETTINGS.systemPromptHint}
        </p>
      </section>

      <section className="grid grid-cols-3 gap-2.5">
        <Input
          label={SETTINGS.maxTokens}
          type="number"
          min={256}
          max={32768}
          value={maxTokens}
          onChange={(e) => patch({ max_tokens: Number(e.target.value) || 4096 })}
        />
        <Input
          label={SETTINGS.retry}
          type="number"
          min={0}
          max={5}
          value={retry}
          onChange={(e) => patch({ retry: Number(e.target.value) || 0 })}
        />
        <Input
          label={SETTINGS.parallel}
          type="number"
          min={1}
          max={8}
          value={parallel}
          onChange={(e) => patch({ parallel: Math.max(1, Number(e.target.value) || 1) })}
          hint="专用 API 后端会被强制为 1"
        />
      </section>
    </div>
  );
}
