import { create } from "zustand";
import { ipc } from "@/lib/ipc";
import type { Accent, AppConfig, Theme } from "@/lib/types";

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
  version: 3,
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
  window: { w: 1280, h: 840, x: null, y: null },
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
  save: () => Promise<void>;
  setLegacy: (v: import("@/lib/types").LegacyPreview | null) => void;
}

let saveTimer: ReturnType<typeof setTimeout> | null = null;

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
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => void get().save(), 400);
  },

  patchProvider: (key, patch) => {
    const cur = get().config;
    const providers = {
      ...cur.providers,
      [key]: { ...cur.providers[key], ...patch },
    };
    set({ config: { ...cur, providers }, dirty: true });
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => void get().save(), 400);
  },

  save: async () => {
    const { config, saving } = get();
    if (saving) return;
    set({ saving: true });
    await ipc
      .configSave(config)
      .then(() => set({ dirty: false }))
      .catch((e) => console.error("[config] 保存失败", e))
      .finally(() => set({ saving: false }));
  },

  setLegacy: (v) => set({ legacy: v }),
}));
