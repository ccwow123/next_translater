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
反译的目标语言取顶部「源语言」：选具体语言就用它，选「自动检测」时按原文内容推断，
两者相同（比如中文译中文）会直接提示无法反译。
反译结果写进独立的「回译」列（点工具栏「显示回译」开合），与原文不一致的片段会高亮，
原文列不会被覆盖。
提示词里的方向一律由程序按实际方向生成，自定义的「附加提示词」只描述风格与约束，
所以换语言对、批量、反译都不会被写死的方向带偏。
「双向编辑」页同样支持拖拽：拖入 1 个文件当原文，拖入 2 个则第一个当原文、第二个当译文配对。

【三之二、译文的过期标记与撤销】
1. 改过原文、译文还留着时，该行状态点会变成琥珀色：提示这条译文可能过期。
   「批量正译」会顺带重翻这些过期段，导出前也会提醒还有多少段没过期处理。
2. Ctrl+Z 撤销、Ctrl+Shift+Z（或 Ctrl+Y）重做，同一格里连续输入会合并成一步；
   工具栏也有撤销 / 重做按钮。
3. 编辑内容会自动存草稿，关掉窗口重开「双向编辑」会恢复上次的段落；删光所有段即清空草稿。

【四、批量翻译】
1. 左侧选「批量」，加入文件有三种方式，可以混用，重复的路径会自动去重：
   · 「选择文件夹」：选一个目录，递归收集其中全部文本文件。
   · 「读取文件列表」：选一个 .txt 清单，一行写一个路径，空行与 # 开头的行忽略；
     每行可以写目录（递归展开），也可以写单个文件。
   · 直接把文件或文件夹拖进「批量」窗口，文件夹同样自动递归展开。
   只收 .md / .markdown / .txt / .text / .json（扩展名不分大小写），其余静默忽略。
   清单里请写绝对路径（相对路径按程序工作目录解析，通常找不到），
   并用 UTF-8 保存，否则中文路径会乱码失效。
2. 列表中每行显示字符数与预估 Token（ASCII 4 字符≈1 Token，中日文 1 字符≈1 Token），
   下方统计栏汇总文件数 / 总字符 / 预估 Token / 失败数。
3. 点「开始翻译」才会真正开始；并行数在右上角调：百度认证后官方 QPS=10，并行最多按 10 生效；
   腾讯云 / 阿里云 / 彩云小译按调用计费，官方 QPS 未核实，固定串行；OpenAI 平台按设置并行。
4. 运行中可随时「暂停 / 继续」「停止」，已完成的文件会保留；
   单个文件失败按「设置 → 提示词与质量」里的重试次数自动重试。
5. 「输出与扫描」里可以调这些：
   · 跳过已存在的译文：开着时目标位置已有同名译文就直接跳过，不会覆盖。
   · 输出目录：留空写回源文件旁边；选了目录还可以勾「保留目录结构」，
     按源目录的相对路径分开放，避免不同目录的同名文件互相覆盖。
   · 文件名后缀：留空用「-目标语言翻译」，也可以写 -en、_译文 这类固定后缀。
   · 扫描扩展名 / 排除目录：扩展名留空用内置白名单；排除项里写 .git、node_modules
     这类目录名，路径中命中任一段就跳过（默认已排除常见的几个）。
   改完点「重新预检」会按新设置重算每个文件的译文落点与「已有译文」标记。
6. 列表上方可切换状态筛选（全部 / 等待 / 翻译中 / 完成 / 失败 / 跳过）、按名称或字符数搜索排序；
   每行右侧三个按钮分别是「在双向编辑中校对」「打开译文」「从列表移除」，
   点文件名可直接在资源管理器中定位源文件。工具栏「清空列表」会清掉列表与所有行状态。
7. 运行中顶部会出现总进度条（已完成 x/y 与百分比）；切到别的页面任务不会中断，
   回到「批量」会自动把后台任务的进度和状态拉回来，暂停 / 停止依然可用。
8. 结束自动在桌面生成「翻译报告_时间戳.txt」，含逐文件状态与备注，
   并汇总完成 / 结构异常 / 失败 / 跳过 / 未处理数量；列表底部可直接「打开报告」或定位报告目录。
9. 有文件失败时，工具栏会出现「重跑失败项 (N)」：只把失败的文件重新送一遍，
   其余行的状态原样保留；重跑会覆盖上次可能写了一半的译文，跑完再出新的报告。
10. 「翻译」页和「双向编辑」页工具栏都有「加入批量」：把当前打开的文件直接塞进批量队列。

【五、窗口与剪贴板】
1. 置顶：设置 → 窗口与剪贴板 打开「置顶窗口」，或点左侧边栏「设置」下方的图钉；
   两个入口是同一个开关，点一下立刻生效。
2. 贴边自动收起：窗口贴住屏幕左 / 右边（或上边）后，鼠标离开窗口并停留片刻，
   窗口会收成一条窄边；把鼠标移到条带上、或点任务栏重新聚焦即可展开。
   · 收起延迟与条带宽度都能在设置里调；下边不支持（任务栏在那里）。
   · 窗口最大化时不会收起；拖标题栏时（鼠标还在窗口上）也不会误收。
   · 窗口位置与尺寸会自动记住，下次启动还原；换了显示器导致位置越界则回到屏幕中央。
3. 剪贴板监控：设置 → 窗口与剪贴板 打开「监控剪贴板」后，复制文本会被读到「翻译」页；
   界面只显示字数，内容只在内存里，不写日志、不落盘。
   · 「自动翻译」打开时，新内容直接用当前后端与语言方向翻译，译文自动出现在输出区；
     判定为与目标语言相同（复制中文、目标也是中文）会跳过并说明原因。
   · 你自己在输入框里敲过 / 载入过文件后，剪贴板内容不再覆盖它；
     输入区右上角出现「已锁定 · 恢复自动填入」，点了才填。
   · 翻译页正在手动翻译、或批量任务在跑时，剪贴板自动翻译会让路，只在状态栏提示。
   · 复制敏感内容前，点状态栏右侧的「监控中」图标可临时暂停本次会话（不落盘）。
   · 超过上限（默认 8000 字符）的内容直接忽略；打开监控不会回头翻译剪贴板里的旧内容。

【六、小贴士】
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
