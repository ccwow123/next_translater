import { create } from "zustand";
import { ipc } from "@/lib/ipc";
import type { Accent, AppConfig, SelectionConfig, Theme, WindowState } from "@/lib/types";

const ACCENTS: Accent[] = ["blue", "violet", "teal", "amber", "rose"];

/** 界面字号百分比的可调区间与默认值，设置页滑块与 CSS 变量共用 */
export const FONT_SCALE_MIN = 85;
export const FONT_SCALE_MAX = 130;
export const FONT_SCALE_DEFAULT = 100;

/** 把任意输入钳制成合法的百分数，NaN / 0 / undefined 一律回默认值 */
export function clampFontScale(v: number | undefined | null): number {
  if (typeof v !== "number" || !Number.isFinite(v) || v <= 0) return FONT_SCALE_DEFAULT;
  return Math.min(FONT_SCALE_MAX, Math.max(FONT_SCALE_MIN, Math.round(v)));
}

export const DEFAULT_CONFIG: AppConfig = {
  version: 4,
  backend: "baidu",
  from: "自动检测",
  to: "中文",
  theme: "dark",
  accent: "blue",
  font_scale: FONT_SCALE_DEFAULT,
  max_tokens: 4096,
  retry: 2,
  parallel: 3,
  system: "",
  // 几何 0 / null = 从未记录，启动沿用 tauri.conf 的中置尺寸
  window: {
    w: 0,
    h: 0,
    x: null,
    y: null,
    always_on_top: false,
    auto_hide: false,
    auto_hide_delay_ms: 700,
    auto_hide_strip_px: 8,
  },
  clipboard: { watch: false, auto_translate: false, popup: true, max_chars: 8000 },
  selection: {
    enabled: false,
    hotkey: "Alt+Q",
    auto_on_select: false,
    auto_delay_ms: 150,
    restore_clipboard: true,
    replace_enabled: true,
    max_chars: 8000,
  },
  providers: {
    baidu: { appid: "", secret: "", mode: "llm" },
    siliconflow: {
      api_key: "",
      base_url: "https://api.siliconflow.cn/v1",
      model: "",
    },
    lmstudio: { base_url: "http://localhost:1234/v1", model: "" },
    tencent: { secret_id: "", secret_key: "", region: "ap-guangzhou" },
    alicloud: { access_key_id: "", access_key_secret: "" },
    caiyun: { token: "" },
  },
  custom_platforms: [],
  models: {},
  legacy_imported: false,
};

/** 把主题、强调色与字号倍率写到 <html> 上，纯 CSS 变量切换，无重渲染 */
export function applyAppearance(theme: Theme, accent: Accent, fontScale: number) {
  const root = document.documentElement;
  const resolved =
    theme === "system"
      ? window.matchMedia("(prefers-color-scheme: light)").matches
        ? "light"
        : "dark"
      : theme;

  root.classList.toggle("light", resolved === "light");
  root.classList.toggle("dark", resolved === "dark");
  root.dataset.accent = ACCENTS.includes(accent) ? accent : "blue";
  root.dataset.themeMode = theme;
  root.style.setProperty("--font-scale", String(clampFontScale(fontScale) / 100));
}

let systemWatcher: MediaQueryList | null = null;

/** 跟随系统时监听系统主题变化 */
function watchSystemTheme(get: () => ConfigState) {
  if (systemWatcher) return;
  systemWatcher = window.matchMedia("(prefers-color-scheme: light)");
  systemWatcher.addEventListener("change", () => {
    const { config } = get();
    if (config.theme === "system") {
      applyAppearance("system", config.accent, config.font_scale);
    }
  });
}

interface ConfigState {
  config: AppConfig;
  loaded: boolean;
  dirty: boolean;
  saving: boolean;
  /** 旧配置导入预览；null 表示没有或已处理过 */
  legacy: import("@/lib/types").LegacyPreview | null;

  load: () => Promise<void>;
  patch: (patch: Partial<AppConfig>) => void;
  patchProvider: <K extends keyof AppConfig["providers"]>(
    key: K,
    patch: Partial<AppConfig["providers"][K]>,
  ) => void;
  /**
   * 改窗口行为（置顶 / 贴边收起 / 延迟 / 条宽）。
   * 置顶与收起是「点下去必须立刻看到」的开关，所以除了 400ms 防抖落盘，
   * 还会立刻下发 `window_apply`；侧边栏图钉与设置页共用这一条路径。
   */
  setWindowBehavior: (p: Partial<WindowState>) => void;
  /**
   * 改划词设置。开关与热键是「点下去必须立刻生效」的字段，所以立刻下发
   * `selection_apply` 让 Rust 重注册热键/钩子；延迟滑块交给 400ms 防抖落盘。
   */
  setSelectionBehavior: (p: Partial<SelectionConfig>) => void;
  save: () => Promise<void>;
  setLegacy: (v: import("@/lib/types").LegacyPreview | null) => void;
}

let saveTimer: ReturnType<typeof setTimeout> | null = null;

/** 统一的落盘节流：任意 patch 都是 400ms 内合并成一次 config_save */
function scheduleSave(get: () => ConfigState) {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => void get().save(), 400);
}

export const useConfig = create<ConfigState>((set, get) => ({
  config: DEFAULT_CONFIG,
  loaded: false,
  dirty: false,
  saving: false,
  legacy: null,

  load: async () => {
    const res = await ipc.configLoad().catch((e) => {
      console.error("[config] 加载失败，使用默认值", e);
      return { config: DEFAULT_CONFIG, decrypt_failures: [] as string[] };
    });
    const cfg = res.config ?? DEFAULT_CONFIG;
    if (res.decrypt_failures?.length) {
      console.error("[config] 以下密钥解密失败，需要重填：", res.decrypt_failures);
    }
    applyAppearance(cfg.theme, cfg.accent, cfg.font_scale);
    watchSystemTheme(get);
    set({ config: cfg, loaded: true, dirty: false });

    // 首次启动检测旧配置：只有没导入过才探
    if (!cfg.legacy_imported) {
      const legacy = await ipc.configImportPreview().catch(() => null);
      if (legacy) set({ legacy });
    }
  },

  patch: (p) => {
    const next = { ...get().config, ...p };
    set({ config: next, dirty: true });
    if (p.theme || p.accent || p.font_scale !== undefined) {
      applyAppearance(next.theme, next.accent, next.font_scale);
    }
    scheduleSave(get);
  },

  patchProvider: (key, patch) => {
    const cur = get().config;
    const providers = {
      ...cur.providers,
      [key]: { ...cur.providers[key], ...patch },
    };
    set({ config: { ...cur, providers }, dirty: true });
    scheduleSave(get);
  },

  setWindowBehavior: (p) => {
    const cur = get().config;
    const window = { ...cur.window, ...p };
    set({ config: { ...cur, window }, dirty: true });
    scheduleSave(get);

    // 只给「开关类」字段做即时生效；拖延迟/条宽滑块时交给防抖后的 config_save，
    // 否则每拖一格都发一次跨进程调用
    if (p.always_on_top === undefined && p.auto_hide === undefined) return;
    void ipc
      .windowApply({
        always_on_top: window.always_on_top,
        auto_hide: window.auto_hide,
        auto_hide_delay_ms: window.auto_hide_delay_ms,
        auto_hide_strip_px: window.auto_hide_strip_px,
      })
      .catch((e) => console.error("[window] 即时生效失败", e));
  },

  setSelectionBehavior: (p) => {
    const cur = get().config;
    const selection = { ...cur.selection, ...p };
    set({ config: { ...cur, selection }, dirty: true });
    scheduleSave(get);

    // 只给「开关 / 热键」做即时生效；拖延迟滑块交给防抖后的 config_save
    if (
      p.enabled === undefined &&
      p.auto_on_select === undefined &&
      p.hotkey === undefined &&
      p.replace_enabled === undefined
    ) {
      return;
    }
    void ipc
      .selectionApply(selection)
      .catch((e) => console.error("[selection] 即时生效失败", e));
  },

  save: async () => {
    const { config, saving } = get();
    if (saving) return;
    set({ saving: true });
    await ipc
      .configSave(config)
      // 只有写的时候配置没再变才清脏标记；写盘期间来的 patch 必须留着重写一次
      .then(() => {
        if (get().config === config) set({ dirty: false });
      })
      .catch((e) => console.error("[config] 保存失败", e))
      .finally(() => set({ saving: false }));

    // 拖动窗口这类高频 patch 会撞上「正在保存」，那一轮的定时器已经被消耗掉了
    if (get().dirty) scheduleSave(get);
  },

  setLegacy: (v) => set({ legacy: v }),
}));
