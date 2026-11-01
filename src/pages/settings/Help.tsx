import { Download, Info } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { ipc } from "@/lib/ipc";
import { APP, LEGACY } from "@/lib/strings";
import { toast } from "@/components/ui/Toast";
import { useConfig } from "@/store/config";

const USAGE = `【一、功能简介】
自由翻译器是一款多功能翻译工具，支持多种翻译后端，可实时翻译、批量翻译、编辑译文与反翻译并保存。

  · 翻译后端：专用翻译 API（百度翻译、腾讯云机器翻译、阿里云机器翻译、彩云小译）
             与「OpenAI 平台」两大类；硅基流动、LM Studio 本地、DeepSeek 等
             OpenAI 兼容服务都在「设置 → OpenAI 平台」里自建，可测连接并拉模型。
  · 核心能力：单文件翻译、批量翻译、断点续传、Markdown 排版保留、
             翻译报告、拖拽加载、双向编辑与反翻译。

【二、基本翻译（单文件）】
1. 左侧选「翻译」，点「从文件加载」选择文件，或直接把文件拖进窗口。
2. 顶部选择翻译后端、源语言 / 目标语言；专用 API 在「设置 → 翻译后端」里填，
   OpenAI 兼容的大模型在「设置 → OpenAI 平台」里填。
3. 点「翻译」结果只在输出区显示；勾上「翻译并导出」则按
   「原文件名-目标语言翻译.原扩展名」保存到原目录。
4. 需要人工调整时，去「双向编辑」对照原文与译文修改，再导出。

【三、反翻译】
在「双向编辑」里可对译文执行反向翻译（译文→原文），用来核对 AI 是否忠实还原内容。
「双向编辑」页同样支持拖拽：拖入 1 个文件当原文，拖入 2 个则第一个当原文、第二个当译文配对。

【四、批量翻译】
1. 左侧选「批量」，点「选择文件夹」读取其中全部文本文件（.md / .txt / .json 等），
   或点「读取文件列表」选一个 .txt，按行填写文件地址，# 开头的行会被忽略。
2. 文件进入待处理列表后，点「开始翻译」才会真正开始。
3. 运行中可随时「暂停 / 继续」「停止」，已完成的文件会保留。
4. 结束自动在桌面生成翻译报告，并给出成功 / 结构异常 / 失败数量。

【五、小贴士】
  · 批量每个文件失败会自动重试（次数在设置里调）；单文件支持「取消」并可断点续传。
  · 翻译会保留 Markdown 排版（代码块 / 表格 / 标题 / 列表），
    并校验原文与译文段落数，异常时在输出区提示。
  · 全部配置自动保存，API Key 采用 Windows 加密存储（DPAPI）。
  · 同一时间只会运行一个实例，重复启动会把已有窗口提到前台。`;

export function Help() {
  const setLegacy = useConfig((s) => s.setLegacy);

  const importLegacy = async () => {
    const preview = await ipc.configImportPreview().catch((e) => {
      toast.error(String(e));
      return null;
    });
    if (!preview) {
      toast.info(LEGACY.nothing);
      return;
    }
    setLegacy(preview);
  };

  return (
    <div className="flex max-w-[760px] flex-col gap-3">
      <section className="rounded-panel border border-line bg-bg-surface">
        <header className="flex items-center gap-2 border-b border-line px-3.5 py-2">
          <Info className="size-3.5 text-accent" />
          <h2 className="text-section text-fg">使用说明</h2>
        </header>
        <pre className="selectable max-h-[46vh] overflow-auto whitespace-pre-wrap px-3.5 py-3 font-sans text-tiny leading-relaxed text-fg-muted">
          {USAGE}
        </pre>
      </section>

      <section className="flex items-center gap-3 rounded-panel border border-line bg-bg-surface px-3.5 py-3">
        <div className="min-w-0 flex-1">
          <h2 className="text-section text-fg">从旧版导入</h2>
          <p className="mt-0.5 text-tiny leading-relaxed text-fg-subtle">
            读取旧版「自由翻译器」的配置文件，把后端参数与密钥一并带过来；旧文件只读，不会被改动。
          </p>
        </div>
        <Button size="sm" variant="secondary" icon={<Download className="size-3.5" />} onClick={importLegacy}>
          从旧版导入
        </Button>
      </section>

      <section className="rounded-panel border border-line bg-bg-surface px-3.5 py-3">
        <h2 className="text-section text-fg">关于</h2>
        <dl className="mt-2 grid grid-cols-[88px_1fr] gap-y-1.5 text-tiny">
          <dt className="text-fg-subtle">应用</dt>
          <dd className="text-fg">{APP.name}</dd>
          <dt className="text-fg-subtle">版本</dt>
          <dd className="font-mono text-code text-fg">v{APP.version}（Tauri 2）</dd>
          <dt className="text-fg-subtle">可执行文件</dt>
          <dd className="font-mono text-code text-fg">{APP.exeName}</dd>
          <dt className="text-fg-subtle">配置目录</dt>
          <dd className="font-mono text-code text-fg-muted">%APPDATA%\com.files.next-translater</dd>
        </dl>
      </section>
    </div>
  );
}
