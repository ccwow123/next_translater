/**
 * 全部界面中文文案集中在这里，便于以后接 i18n。
 * 禁止在组件里写死中文，一律从这里取。
 */

export const APP = {
  name: "自由翻译器",
  version: "3.0.0",
  subtitle: "本地翻译工作台",
  exeName: "next-translater.exe",
} as const;

export const NAV = {
  translate: "翻译",
  batch: "批量",
  editor: "双向编辑",
  settings: "设置",
} as const;

/** 兜底语言表：正常路径按当前后端从 ipc.languagesList 动态拉取（text/lang.rs 是唯一数据源） */
export const LANG = {
  auto: "自动检测",
  options: ["中文", "英文", "日文", "韩文", "法文", "德文", "俄文"],
} as const;

export const BACKEND = {
  baidu: "百度翻译",
  tencent: "腾讯云机器翻译",
  alicloud: "阿里云机器翻译",
  caiyun: "彩云小译",
  /** 仅用于兜底显示旧配置里的后端 id，界面上已不再作为可选项 */
  siliconflow: "硅基流动",
  lmstudio: "LM Studio 本地",
  customPrefix: "OpenAI·",
  groupApi: "── 专用翻译 API ──",
  groupPlatform: "── OpenAI 平台 ──",
} as const;

export const TRANSLATE = {
  inputPlaceholder: "粘贴、拖入文件，或点「从文件加载」开始……",
  outputPlaceholder: "译文会在这里按块逐步出现",
  start: "翻译",
  cancel: "取消",
  clear: "清空输入",
  loadFile: "从文件加载",
  exportOn: "翻译并导出",
  saveAs: "保存到文件",
  saveAsDefault: "译文.md",
  copy: "复制译文",
  chars: "字符",
  swap: "交换源/目标语言",
  resumeOn: "断点续传已启用",
  resumeHit: (n: number) => `复用 ${n} 段已完成译文`,
  warnSegments: "段落数与原文不一致，AI 可能吞段，请核对译文",
  emptyInput: "请先输入要翻译的文本",
  runTitle: "翻译（Ctrl+Enter）",
  runExportTitle: "翻译并导出（Ctrl+Shift+Enter 可直接执行一次）",
  dragging: "松开鼠标载入文件",
  addToBatch: "加入批量",
  addToBatchHint: "把当前文件加入批量队列，统一处理",
} as const;

export const BATCH = {
  pickDir: "选择文件夹",
  readList: "读取文件列表",
  start: "开始翻译",
  pause: "暂停",
  resume: "继续",
  stop: "停止",
  rerunFailed: "重跑失败项",
  rerunHint: "只重跑本次失败的文件，其它行的状态保持不变",
  parallel: "并行数",
  parallelLocked: "该后端按调用计费，并行固定为 1",
  parallelBaidu: "百度认证后 QPS=10，并行最多按 10 生效",
  files: "文件数",
  chars: "总字符",
  tokens: "预估 Token",
  failed: "失败",
  skipExisting: "跳过已存在的译文",
  empty: "还没有加入文件。选择一个文件夹、读取一行一个路径的清单，或把文件/文件夹直接拖进这个窗口。",
  dragging: "松开鼠标加入文件（文件夹会自动递归展开）",
  colFile: "文件",
  colChars: "字符",
  colTokens: "Token",
  colStatus: "状态",
  colActions: "操作",
  reportAt: (p: string) => `报告已写入 ${p}`,
  statusPending: "等待",
  statusRunning: "翻译中",
  statusDone: "完成",
  statusWarn: "告警",
  statusFailed: "失败",
  statusSkipped: "跳过",

  /* 列表管理 */
  clear: "清空列表",
  clearConfirm: "清空后列表与各文件状态都会丢失，确定清空？",
  removeEntry: "从列表移除",
  revealFile: "在资源管理器中定位",
  openResult: "打开译文",
  proofread: "在双向编辑中校对",
  searchPlaceholder: "搜索文件名或路径",
  sortName: "按名称",
  sortChars: "按字符数",
  filterAll: "全部",
  filterPending: "等待",
  filterRunning: "翻译中",
  filterDone: "完成",
  filterFailed: "失败",
  filterSkipped: "跳过",

  /* 进度 */
  progress: (done: number, total: number) =>
    `已完成 ${done} / ${total}（${total ? Math.round((done / total) * 100) : 0}%）`,
  willSkip: (n: number) => `${n} 个已有译文，将跳过`,
  outExists: "已有同名译文，开始后会被跳过",

  /* 选项 */
  options: "输出与扫描",
  optionsHint: "改动只影响之后加入的文件；已加入的列表可用「重新预检」刷新。",
  skipExistingHint: "目标位置已有同名译文时直接跳过，不覆盖",
  outDir: "输出目录",
  outDirHint: "留空表示写回源文件旁边",
  pickOutDir: "选择目录",
  outDirClear: "改用源目录",
  suffix: "文件名后缀",
  suffixHint: "留空用「-目标语言翻译」，例如 -en 或 _译文",
  keepTree: "保留目录结构",
  keepTreeHint: "指定输出目录时，按源目录的相对路径分开放",
  exts: "扫描扩展名",
  extsHint: "逗号分隔，留空用内置白名单 md/markdown/txt/text/json",
  excludes: "排除目录 / 文件",
  excludesHint: "逗号分隔，命中任一路径段即跳过，例如 .git、node_modules",
  rescan: "重新预检",
  rescanDone: "已按当前设置重新扫描",

  /* 报告 */
  openReport: "打开报告",
  openReportDir: "打开报告目录",
  reportMissing: "报告文件不存在",
} as const;

export const EDITOR = {
  loadSource: "加载原文",
  loadPair: "加载原文+译文",
  addToBatch: "加入批量",
  addToBatchHint: "把当前原文加入批量队列，统一处理",
  mode: "分段方式",
  paragraph: "按段落",
  sentence: "按句子",
  translateAll: "批量正译",
  reverseAll: "批量反译",
  export: "导出",
  insertBelow: "在下方插入段",
  deleteRow: "删除本段",
  translateOne: "翻译本段",
  reverseOne: "反向翻译本段",
  empty: "加载一个文件后开始分段；也可以把文件直接拖进这个窗口（拖两个即原文+译文配对）。",
  dragging: "松开鼠标载入文件（拖两个即原文+译文配对）",
  colIndex: "#",
  colSource: "原文",
  colTarget: "译文",
  colBack: "回译",
  filterAll: "全部",
  filterIdle: "未译",
  filterDone: "已译",
  filterError: "异常",
  showBack: "显示回译",
  hideBack: "隐藏回译",
  staleHint: "原文改过，这条译文可能已经过期，建议重新翻译本段",
  backDiffHint: "与原文不一致的片段",
  undo: "撤销（Ctrl+Z）",
  redo: "重做（Ctrl+Shift+Z）",

  /* 查找 / 替换 */
  findHint: "查找 / 替换（Ctrl+F 查找，Ctrl+H 换到替换）",
  findPlaceholder: "查找内容（Enter 下一个 / Shift+Enter 上一个）",
  replacePlaceholder: "替换为",
    matchPos: (i: number, n: number) => `${i} / ${n} 段`,
  noMatch: "没有命中",
  scopeDst: "译文",
  scopeSrc: "原文",
  scopeBoth: "原文+译文",
  replaceAll: "替换全部",
  replaced: (n: number) => `已替换 ${n} 段`,
} as const;

export const SETTINGS = {
  backends: "翻译后端",
  platforms: "OpenAI 平台",
  prompts: "提示词与质量",
  appearance: "外观",
  behavior: "窗口与剪贴板",
  agent: "Agent 接口",
  logs: "日志",
  help: "帮助",
  testConnection: "测试连接",
  testing: "测试中…",
  fetchModels: "获取模型",
  fetching: "获取中…",
  saved: "配置已保存",
  saveFailed: "配置保存失败",
  secretShow: "显示",
  secretHide: "隐藏",
  maxTokens: "最大输出 token",
  retry: "失败重试次数",
  parallel: "并行数",
  systemPrompt: "附加提示词",
  resetPrompt: "清空自定义",
  systemPromptHint:
    "角色与语言方向由程序按当前语言对动态生成（含批量、反译），这里只写风格与约束，" +
    "可用 {from} / {to} 引用实际方向。留空即只用内置要求；只有 LLM 类后端会用到这段。",
  themeDark: "深色",
  themeLight: "浅色",
  themeSystem: "跟随系统",
  accent: "强调色",
  fontSize: "字体大小",
  fontSizeHint: "拖动即刻生效，自动保存；图标与间距不跟着放大。",
  fontSizeReset: "恢复 100%",
  fontPreviewTitle: "译文预览",
  fontPreviewBody: "人工翻译是理解的开始，机器翻译是效率的开始。",
  fontPreviewNote: "小字说明：字符 128 · Token 96",
  reload: "重载",
  openLogDir: "打开目录",
  levelAll: "全部级别",
  importLegacy: "从旧版导入",
  about: "关于",
} as const;

export const BEHAVIOR = {
  /* 侧边栏图钉 */
  pin: "置顶",
  pinned: "已置顶",
  pinHint: "窗口置顶：始终浮在其他程序之上（点击切换）",

  /* 窗口组 */
  windowTitle: "窗口",
  alwaysOnTop: "置顶窗口",
  alwaysOnTopHint: "始终浮在其他程序之上；侧边栏「设置」下方的图钉是同一个开关。",
  autoHide: "贴边自动收起",
  autoHideHint:
    "窗口贴住屏幕左/右/上边后，鼠标离开片刻就收成一条窄边；鼠标移回条带、或点任务栏重新聚焦即可展开。",
  autoHideDelay: "收起延迟",
  autoHideDelayUnit: "ms",
  autoHideDelayHint: "鼠标离开窗口多久后收起，越短越灵敏、也越容易误触。",
  autoHideStrip: "可见宽度",
  autoHideStripUnit: "px",
  autoHideStripHint: "收起后留在屏幕边缘的条带宽度，太窄不好点回来。",
  autoHideLimits: "下边不支持（任务栏在那里）；窗口最大化时不会收起。",

  /* 剪贴板组 */
  clipboardTitle: "剪贴板",
  watch: "监控剪贴板",
  watchHint: "复制文本后自动读取，界面只显示字数；内容只在内存里，不写日志、不落盘。",
  autoTranslate: "自动翻译",
  autoTranslateHint:
    "读到新内容就用当前后端与语言方向翻译，译文出现在「翻译」页。监控关闭时不可用。",
  popup: "复制后弹出浮层",
  popupHint:
    "翻译完成后在鼠标旁弹出与划词相同的浮层，点浮层外收起。它不会抢走焦点，可边看边继续输入。仅在自动翻译开启时有效。",
  maxChars: "忽略超长内容",
  maxCharsUnit: "字符",
  maxCharsHint: "超过这个字符数直接忽略，避免误复制大段文本触发计费调用。",
  privacy:
    "剪贴板里可能是密码、密钥或别人的私聊。建议只在需要时打开监控；复制敏感内容前先用状态栏的监控图标临时暂停。",

  /* 划词翻译组 */
  selectionTitle: "划词翻译",
  selectionEnabled: "启用划词翻译",
  selectionEnabledHint:
    "在任意程序中选中文字后触发翻译，并在光标旁弹出小窗；关闭时不注册任何热键与鼠标钩子。",
  selectionHotkey: "全局快捷键",
  selectionHotkeyHint:
    "点击后按下想要的组合键即可录入；修改立即生效，被其它程序占用时会提示。",
  selectionHotkeyRecording: "按下组合键…（Esc 取消）",
  selectionHotkeyNeedMod: "请加上 Ctrl / Alt / Shift 等修饰键",
  selectionAuto: "选中后自动翻译",
  selectionAutoHint:
    "鼠标划词松手后自动触发；在文件管理器里拖选文件也可能误触，建议按需开启。",
  selectionAutoDelay: "松手延迟",
  selectionAutoDelayUnit: "ms",
  selectionAutoDelayHint: "松手后等待多久再取词，太短容易抢在程序更新选区之前。",
  selectionRestore: "取词后恢复剪贴板",
  selectionRestoreHint:
    "划词会临时模拟 Ctrl+C；开启后把原来的剪贴板文本写回（原本是图片等非文本时无法恢复）。",
  selectionMaxChars: "忽略超长内容",
  selectionMaxCharsHint: "超过这个字符数直接忽略，避免误选整篇文档触发计费调用。",
  selectionReplace: "允许替换源文本",
  selectionReplaceHint:
    "浮层上多一个「替换」按钮：点一下就把译文粘贴回原程序，覆盖刚才选中的内容。只在不抢焦点的最后一步执行，且只有可编辑的地方才可用；改错了用目标程序的 Ctrl+Z 撤销。",
  selectionPrivacy:
    "划词取到的文字只在内存与浮层之间流转，不写日志、不落盘；取词期间剪贴板监控会临时让路。",
} as const;

/** 划词浮层窗口（独立 webview）里的文案 */
export const SELECTION = {
  loading: "翻译中…",
  close: "关闭（Esc）",
  copy: "复制译文",
  copied: "已复制",
  replace: "替换原文",
  replacing: "替换中…",
  /** 悬停说明：替换要动源文档，先说清代价 */
  replaceHint: "把译文粘贴回原程序，覆盖刚才选中的内容；改错了用目标程序的 Ctrl+Z 撤销",
  /** 替换按钮置灰的原因，key 与后端 `replace_block` 对应 */
  replaceBlockReason: (key: string) =>
    key === "disabled"
      ? "设置里已关闭「允许替换源文本」"
      : "这里不可编辑（没有文本光标），替换会粘到别处",
  replaced: "已替换（Ctrl+Z 可撤销）",
  empty: "没有取到选中文本",
  srcTitle: "原文",
  privacy: "内容仅在内存中处理",
} as const;

export const CLIP = {
  /* 状态栏指示 */
  watching: "剪贴板监控中（点击暂停）",
  paused: "剪贴板监控已暂停（点击恢复）",
  badgeWatching: "监控中",
  badgePaused: "已暂停",
  pausedStatus: "剪贴板监控已暂停，复制内容不会被读取",
  resumedStatus: "剪贴板监控已恢复",

  /* 状态栏消息 */
  read: (n: number) => `已读取剪贴板（${n} 字）`,
  translated: (n: number) => `剪贴板翻译完成（${n} 字）`,
  translating: "剪贴板翻译中…",
  failedOnce: "剪贴板自动翻译失败，之后只在这里提示",
  tooLong: (n: number) => `剪贴板内容 ${n} 字，超过上限已忽略`,
  sameLanguage: (lang: string) => `判定为${lang}，与目标语言相同，已跳过`,
  busy: "已有翻译任务在跑，剪贴板自动翻译本次让路",

  /* 翻译页胶囊 */
  pillNew: (n: number) => `剪贴板有新内容 · ${n} 字`,
  pillLocked: "已锁定 · 恢复自动填入",
  pillRunning: "剪贴板翻译中…",
  pillFailed: "剪贴板翻译失败 · 填入重试",
} as const;

export const LEGACY = {
  title: "发现旧版配置",
  desc: "检测到旧版「自由翻译器」的配置文件，可以把后端参数与密钥一并导入，无需重新填写。",
  importAll: "全部导入",
  importSettingsOnly: "只导入设置",
  skip: "暂不导入",
  path: "旧配置路径",
  noKey: "无可解密密钥",
  cannotDecrypt: "有密钥无法解密（可能换了 Windows 账户），导入后需要重填",
  done: (n: number) => `已导入 ${n} 项配置`,
  nothing: "旧版配置里没有可导入的内容",
} as const;

export const COMMON = {
  ok: "确定",
  cancel: "取消",
  close: "关闭",
  save: "保存",
  delete: "删除",
  add: "新增",
  edit: "编辑",
  copy: "复制",
  copied: "已复制",
  loading: "加载中…",
  retry: "重试",
  error: "出错了",
  warning: "注意",
  empty: "暂无内容",
  required: "必填",
  nameDuplicate: "名称已存在",
  confirmDelete: (n: string) => `确定删除「${n}」？`,
} as const;
