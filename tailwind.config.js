/** @type {import('tailwindcss').Config} */
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        bg: {
          base: "rgb(var(--bg-base) / <alpha-value>)",
          surface: "rgb(var(--bg-surface) / <alpha-value>)",
          elevated: "rgb(var(--bg-elevated) / <alpha-value>)",
          hover: "rgb(var(--bg-hover) / <alpha-value>)",
        },
        line: {
          DEFAULT: "rgb(var(--border) / <alpha-value>)",
          strong: "rgb(var(--border-strong) / <alpha-value>)",
        },
        fg: {
          DEFAULT: "rgb(var(--fg) / <alpha-value>)",
          muted: "rgb(var(--fg-muted) / <alpha-value>)",
          subtle: "rgb(var(--fg-subtle) / <alpha-value>)",
          inverse: "rgb(var(--fg-inverse) / <alpha-value>)",
        },
        accent: {
          DEFAULT: "rgb(var(--accent) / <alpha-value>)",
          hover: "rgb(var(--accent-hover) / <alpha-value>)",
          light: "rgb(var(--accent-light) / <alpha-value>)",
        },
        success: "rgb(var(--success) / <alpha-value>)",
        warn: "rgb(var(--warn) / <alpha-value>)",
        danger: "rgb(var(--danger) / <alpha-value>)",
        info: "rgb(var(--info) / <alpha-value>)",
      },
      fontFamily: {
        sans: [
          "Noto Sans SC",
          "Microsoft YaHei UI",
          "Microsoft YaHei",
          "Segoe UI",
          "system-ui",
          "sans-serif",
        ],
        mono: [
          "JetBrains Mono",
          "Cascadia Mono",
          "Consolas",
          "SFMono-Regular",
          "monospace",
        ],
      },
      // 字号全部按 --font-scale 倍率计算，设置里的字体滑块只改这一个变量。
      // 行高同样参与缩放，避免大字配小行高导致裁切。
      fontSize: {
        title: [
          "calc(20px * var(--font-scale, 1))",
          { lineHeight: "calc(28px * var(--font-scale, 1))", fontWeight: "600" },
        ],
        section: [
          "calc(13px * var(--font-scale, 1))",
          {
            lineHeight: "calc(20px * var(--font-scale, 1))",
            fontWeight: "600",
            letterSpacing: "0.02em",
          },
        ],
        body: ["calc(13px * var(--font-scale, 1))", { lineHeight: "1.55" }],
        tiny: [
          "calc(12px * var(--font-scale, 1))",
          { lineHeight: "calc(18px * var(--font-scale, 1))" },
        ],
        code: ["calc(12px * var(--font-scale, 1))", { lineHeight: "1.6" }],
        micro: [
          "calc(11px * var(--font-scale, 1))",
          { lineHeight: "calc(16px * var(--font-scale, 1))" },
        ],
        nano: [
          "calc(10px * var(--font-scale, 1))",
          { lineHeight: "calc(14px * var(--font-scale, 1))" },
        ],
      },
      borderRadius: {
        panel: "10px",
        control: "6px",
      },
      boxShadow: {
        overlay: "0 16px 48px -12px rgb(0 0 0 / 0.55)",
        panel: "0 1px 2px 0 rgb(0 0 0 / 0.24)",
      },
      transitionDuration: {
        120: "120ms",
        160: "160ms",
        200: "200ms",
      },
      keyframes: {
        fadeUp: {
          from: { opacity: "0", transform: "translateY(4px)" },
          to: { opacity: "1", transform: "translateY(0)" },
        },
      },
      animation: {
        fadeUp: "fadeUp 160ms ease-out",
      },
    },
  },
  plugins: [require("tailwindcss-animate")],
};
