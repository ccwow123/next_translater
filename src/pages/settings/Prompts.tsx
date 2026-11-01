import { RotateCcw } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { Textarea } from "@/components/ui/Textarea";
import { SETTINGS } from "@/lib/strings";
import { useConfig } from "@/store/config";

/** 旧版 build_system_prompt 的四分支输出，作为「恢复默认」的兜底文案 */
const DEFAULT_PROMPT =
  "你是一名专业的自动识别源语言的翻译，请先判断源文本是什么语言，再将其完整翻译为中文。要求：\n" +
  "1. 忠实原文，保持段落结构、换行和标点。\n" +
  "2. 保留原文中的 Markdown 排版标记（如 **加粗**、*斜体*、[链接文字](url)、行内代码 `code`），只翻译其中的文字内容，不要改动这些标记。\n" +
  "3. 术语规范，说明性语气，保持科普基调。\n" +
  "4. 只输出译文本身，不要任何解释、开头语或结尾语。";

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
            icon={<RotateCcw className="size-3.5" />}
            onClick={() => patch({ system: DEFAULT_PROMPT })}
          >
            {SETTINGS.resetPrompt}
          </Button>
        </div>
        <Textarea
          rows={10}
          value={system}
          placeholder={DEFAULT_PROMPT}
          onChange={(e) => patch({ system: e.target.value })}
          className="min-h-[180px]"
        />
        <p className="text-tiny text-fg-subtle">
          留空则按当前语言方向自动生成角色设定；只有 LLM 类后端会使用这段提示词。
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
