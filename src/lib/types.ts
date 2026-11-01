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

export interface WindowState {
  w: number;
  h: number;
  x: number | null;
  y: number | null;
}

/** 磁盘契约，version = 3 */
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
  system: string;
  window: WindowState;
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

export interface FileEntry {
  path: string;
  name: string;
  chars: number;
  tokens: number;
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
}

export type SegmentMode = "paragraph" | "sentence";

export interface Segment {
  index: number;
  src: string;
  dst: string;
  status: "idle" | "running" | "done" | "error";
  message: string;
}

export interface LogLine {
  ts: string;
  level: "INFO" | "WARN" | "ERROR" | "DEBUG";
  message: string;
}
