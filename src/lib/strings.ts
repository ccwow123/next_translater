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

export const LANG = {
  auto: "自动检测",
  options: ["中文", "英文", "日文", "韩文", "法文", "德文", "俄文"],
  sourceOptions: ["自动检测", "中文", "英文", "日文", "韩文", "法文", "德文", "俄文"],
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
  dragging: "松开鼠标载入文件",
} as const;

export const BATCH = {
  pickDir: "选择文件夹",
  readList: "读取文件列表",
  start: "开始翻译",
  pause: "暂停",
  resume: "继续",
  stop: "停止",
  parallel: "并行数",
  parallelLocked: "该后端按调用计费，并行固定为 1",
  files: "文件数",
  chars: "总字符",
  tokens: "预估 Token",
  failed: "失败",
  skipExisting: "跳过已存在的译文",
  empty: "还没有加入文件。选择一个文件夹，或读取一行一个路径的清单。",
  colFile: "文件",
  colChars: "字符",
  colTokens: "Token",
  colStatus: "状态",
  reportAt: (p: string) => `报告已写入 ${p}`,
  statusPending: "等待",
  statusRunning: "翻译中",
  statusDone: "完成",
  statusWarn: "告警",
  statusFailed: "失败",
  statusSkipped: "跳过",
} as const;

export const EDITOR = {
  loadSource: "加载原文",
  loadPair: "加载原文+译文",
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
  filterAll: "全部",
  filterIdle: "未译",
  filterDone: "已译",
  filterError: "异常",
} as const;

export const SETTINGS = {
  backends: "翻译后端",
  platforms: "OpenAI 平台",
  prompts: "提示词与质量",
  appearance: "外观",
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
  systemPrompt: "系统提示词",
  resetPrompt: "恢复默认",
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
