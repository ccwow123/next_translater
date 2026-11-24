/**
 * 与 Rust 端 serde 结构一一对应的类型定义。
 * 改动这里时必须同步 `src-tauri/src/store/schema.rs`，否则运行时字段会静默丢失。
 */

/** 主题模式：跟随系统时由前端监听 matchMedia 决定实际取值 */
export type Theme = "dark" | "light" | "system";

/** 强调色，对应 styles/index.css 里的 html[data-accent="..."] */
export type Accent = "blue" | "violet" | "teal" | "amber" | "rose";

/** 百度：llm 走大模型端点，general 走通用翻译端点 */
export type BaiduMode = "llm" | "general";

export interface BaiduConfig {
  appid: string;
  secret: string;
  mode: BaiduMode;
}

/** 已废弃：内置的硅基流动后端并入 custom_platforms，字段仅用于读旧配置并迁移 */
export interface SiliconflowConfig {
  api_key: string;
  base_url: string;
  model: string;
}

/** 已废弃：内置的 LM Studio 后端并入 custom_platforms，字段仅用于读旧配置并迁移 */
export interface LmStudioConfig {
  base_url: string;
  model: string;
}

export interface TencentConfig {
  secret_id: string;
  secret_key: string;
  region: string;
}

export interface AliyunConfig {
  access_key_id: string;
  access_key_secret: string;
}

export interface CaiyunConfig {
  token: string;
}

export interface Providers {
  baidu: BaiduConfig;
  /** 已废弃，仅保留磁盘契约；启动时会被物化成 custom_platforms 并清空 */
  siliconflow: SiliconflowConfig;
  /** 已废弃，同上 */
  lmstudio: LmStudioConfig;
  tencent: TencentConfig;
  alicloud: AliyunConfig;
  caiyun: CaiyunConfig;
}

export interface CustomPlatform {
  name: string;
  base_url: string;
  api_key: string;
  model: string;
}

/**
 * 窗口几何与行为。语义（写错会每次收起漂移）：
 * - `w` / `h` 是**内尺寸**（物理像素），对应 Rust 的 `set_size`
 * - `x` / `y` 是**外位置**（物理像素，含边框），对应 `set_position`
 * - `w === 0` 或 `x === null` 表示「从未记录」，启动时沿用 tauri.conf 的中置尺寸
 */
export interface WindowState {
  w: number;
  h: number;
  x: number | null;
  y: number | null;
  /** 窗口置顶；侧边栏图钉与设置页开关共用 */
  always_on_top: boolean;
  /** 贴边自动收起 */
  auto_hide: boolean;
  /** 鼠标离开窗口多久后收起（毫秒），200 ~ 3000 */
  auto_hide_delay_ms: number;
  /** 收起后留在屏幕边缘的可见宽度 / 高度（像素），4 ~ 24 */
  auto_hide_strip_px: number;
}

/** 剪贴板监控设置；`watch` 为假时另外两项不生效，但不会被清空 */
export interface ClipboardConfig {
  watch: boolean;
  auto_translate: boolean;
  /** 翻译成功后用划词浮层弹一次（浮层不抢焦点，点外部收起） */
  popup: boolean;
  /** 超过这个字符数直接忽略，200 ~ 50000 */
  max_chars: number;
}

/** 桌面划词翻译设置；`enabled` 为假时完全不注册热键与鼠标钩子 */
export interface SelectionConfig {
  enabled: boolean;
  /** 全局快捷键，如 "Alt+Q" */
  hotkey: string;
  /** 选中后自动触发（否则只走热键） */
  auto_on_select: boolean;
  /** 松手后等待多久再取词（毫秒），50 ~ 2000 */
  auto_delay_ms: number;
  /** 取词后把用户原剪贴板文本写回 */
  restore_clipboard: boolean;
  /** 允许浮层「替换」把译文写回源程序的选区（总开关） */
  replace_enabled: boolean;
  /** 超过这个字符数直接忽略，200 ~ 50000 */
  max_chars: number;
}

/** `window_apply` 的入参：四个窗口行为字段，点击即时生效 */
export interface WindowBehaviorReq {
  always_on_top: boolean;
  auto_hide: boolean;
  auto_hide_delay_ms: number;
  auto_hide_strip_px: number;
}

/** `clipboard://text`：监控读到新内容（日志里只有字数，没有正文） */
export interface ClipboardTextPayload {
  text: string;
  chars: number;
}

/** `clipboard://translated`：自动翻译完成 */
export interface ClipboardTranslatedPayload {
  src: string;
  dst: string;
  /** 能否点「替换」把译文粘回复制时的那个窗口 */
  replaceable: boolean;
  /** 不能替换时的原因："" / "disabled" / "not_editable" */
  replace_block: string;
}

/** `clipboard://paused`：托盘切换了「临时暂停」，状态栏据此同步 */
export interface ClipboardPausedPayload {
  paused: boolean;
}

/** `clipboard://error`：自动翻译失败 */
export interface ClipboardErrorPayload {
  message: string;
}

/** `clipboard://skipped`：这次没翻，并说明为什么 */
export interface ClipboardSkippedPayload {
  reason: "too_long" | "same_language" | "busy";
  chars: number;
  /** 同语言跳过时是判定出的语言显示名，其余为空串 */
  detail: string;
}

/** `selection://loading`：取词成功，开始翻译 */
export interface SelectionLoadingPayload {
  src: string;
}

/** `selection://result`：浮层翻译完成 */
export interface SelectionResultPayload {
  src: string;
  dst: string;
  /** 能否点「替换」改写源文本 */
  replaceable: boolean;
  /** 不能替换时的原因："" / "disabled" / "not_editable" */
  replace_block: string;
}

/** `selection://error`：取词或翻译失败 */
export interface SelectionErrorPayload {
  message: string;
}

/** `selection://skipped`：这次没翻，并说明为什么 */
export interface SelectionSkippedPayload {
  reason: "too_long" | "too_short" | "same_language";
  chars: number;
}

/** 磁盘契约，version = 4 */
export interface AppConfig {
  version: number;
  backend: string;
  from: string;
  to: string;
  theme: Theme;
  accent: Accent;
  /** 界面字号百分比，85 ~ 130，100 为基准；写 CSS 变量 --font-scale */
  font_scale: number;
  max_tokens: number;
  retry: number;
  parallel: number;
  /** 附加提示词：只描述风格与约束，语言方向由后端按 from/to 注入 */
  system: string;
  window: WindowState;
  clipboard: ClipboardConfig;
  selection: SelectionConfig;
  providers: Providers;
  custom_platforms: CustomPlatform[];
  /** 键为 "custom:<平台名>" */
  models: Record<string, string[]>;
  legacy_imported: boolean;
}

/** config_load 的返回：配置本体 + 解密失败的密钥字段名 */
export interface ConfigLoadResult {
  config: AppConfig;
  decrypt_failures: string[];
}

/** 后端标识：4 个专用翻译 API + 用户自建 OpenAI 平台的 "custom:<名称>" */
export type BackendId = "baidu" | "tencent" | "alicloud" | "caiyun" | `custom:${string}`;

/** 旧配置导入预览：只描述"有什么"，不携带密钥明文 */
export interface LegacyPreviewField {
  label: string;
  value: string;
  sensitive: boolean;
}

export interface LegacyPreviewPlatform {
  name: string;
  base_url: string;
  model: string;
  has_key: boolean;
  key_decryptable: boolean;
}

export interface LegacyPreview {
  path: string;
  fields: LegacyPreviewField[];
  platforms: LegacyPreviewPlatform[];
  /** 无法解密的密钥字段名，用于提示用户需要重填 */
  undecryptable: string[];
}

export interface ImportOptions {
  /** 导入哪些后端 id，空数组表示全部 */
  backends: string[];
  import_settings: boolean;
  import_platforms: boolean;
}

export interface TestResult {
  ok: boolean;
  message: string;
  latency_ms: number;
}

/** openai_probe 的返回：连通性 + 拉到的模型列表 */
export interface ProbeResult extends TestResult {
  models: string[];
}

/** 输出位置与命名：dir 为空表示写回源文件旁边 */
export interface OutOptions {
  dir: string;
  /** 文件名后缀，空 = 默认「-目标语言翻译」 */
  suffix: string;
  /** 指定了 dir 时是否保留相对源根的目录结构 */
  keep_tree: boolean;
}

export interface FileEntry {
  path: string;
  name: string;
  chars: number;
  tokens: number;
  /** 按当前输出设置算出来的译文落点 */
  out_path: string;
  /** 落点已存在（开了「跳过已存在的译文」时会被跳过） */
  out_exists: boolean;
}

/** batch_scan 的扫描选项，与 BatchStartReq 里同名字段保持一致 */
export interface ScanOptions {
  /** 目标语言，决定默认文件名后缀 */
  to: string;
  /** 空 = 内置白名单 */
  exts: string[];
  /** 命中任一路径段的目录名/文件名直接跳过 */
  excludes: string[];
  out: OutOptions;
}

export type BatchStatus = "pending" | "running" | "done" | "warn" | "failed" | "skipped";

export interface BatchRow {
  path: string;
  name: string;
  chars: number;
  tokens: number;
  status: BatchStatus;
  message: string;
}

export interface TranslateStartReq {
  text: string;
  backend: BackendId;
  from: string;
  to: string;
  system: string;
  max_tokens: number;
  retry: number;
  /** 非空则写盘并把进度文件放在同路径旁 */
  export_path: string | null;
  /** 允许复用 <export_path>.progress.json */
  resume: boolean;
}

export interface TranslateDonePayload {
  job: number;
  text: string;
  warnings: string[];
  export_path: string | null;
}

export interface BatchStartReq {
  paths: string[];
  backend: BackendId;
  from: string;
  to: string;
  system: string;
  max_tokens: number;
  retry: number;
  parallel: number;
  skip_existing: boolean;
  out: OutOptions;
  exts: string[];
  excludes: string[];
}

export type SegmentMode = "paragraph" | "sentence";

export interface Segment {
  index: number;
  src: string;
  dst: string;
  status: "idle" | "running" | "done" | "error";
  message: string;
  /** 回译结果，只读展示（不参与导出） */
  back?: string;
  /** 生成 dst 时的 src 指纹；与当前 src 不一致即视为译文过期 */
  src_hash?: string;
  /** 译文是否过期（改原文时由编辑器写入，缺失时按指纹兜底判断） */
  stale?: boolean;
}

export interface LogLine {
  ts: string;
  level: "INFO" | "WARN" | "ERROR" | "DEBUG";
  message: string;
}

/** 对外桥的协议说明与启动信息 */
export interface BridgeDoc {
  /** 协议说明全文，编译期嵌入 exe */
  doc: string;
  /** 当前可执行文件的绝对路径 */
  exe: string;
  /** 启动桥模式的命令行开关（--bridge） */
  flag: string;
  /** 可直接粘贴到 AI 助手配置文件的 MCP 接入片段（含真实 exe 路径） */
  mcp_config: string;
}
