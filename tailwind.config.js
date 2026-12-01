/** @type {import('tailwindcss').Config} */
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{vue,ts}"],
  theme: {
    extend: {
      colors: {
        // 清映品牌色板 v1
        // 深靛蓝：主强调色、品牌按钮；靛蓝光：焦点 / 高光 / hover
        accent: {
          DEFAULT: "#1E3A8A",
          deep: "#16306F",
          light: "#3B82F6",
          glow: "rgba(59,130,246,0.30)",
        },
        // 冷黑 / 石墨灰
        base: {
          void: "#0B0D10",
          deep: "#0B0D10",
          panel: "#1A1D22",
          line: "#23272E",
        },
        // 中性色统一为品牌灰阶：银灰 #B8C2CC 承担正文与辅助文字
        neutral: {
          50: "#F5F7FA",
          100: "#E8EDF2",
          200: "#D5DCE4",
          300: "#B8C2CC",
          400: "#98A3AF",
          500: "#7B8794",
          600: "#5B6673",
          700: "#3A424C",
          800: "#1A1D22",
          900: "#0F1216",
          950: "#0B0D10",
        },
      },
      fontFamily: {
        // 几何无衬线：Inter / 思源黑体（Noto Sans SC）/ 微软雅黑
        sans: [
          "Inter",
          "Noto Sans SC",
          "Source Han Sans SC",
          "Microsoft YaHei UI",
          "Microsoft YaHei",
          "Segoe UI",
          "system-ui",
          "sans-serif",
        ],
        brand: [
          "Inter",
          "Noto Sans SC",
          "Source Han Sans SC",
          "Microsoft YaHei UI",
          "Microsoft YaHei",
          "system-ui",
          "sans-serif",
        ],
        // 品牌规范已改为几何无衬线，保留 serif 别名指向同一字族，避免历史类名回退到衬线
        serif: [
          "Inter",
          "Noto Sans SC",
          "Microsoft YaHei UI",
          "system-ui",
          "sans-serif",
        ],
      },
      fontSize: {
        tiny: ["11px", "16px"],
      },
      boxShadow: {
        // 克制的靛蓝辉光，不再使用蓝紫弥散光
        glow: "0 0 22px rgba(30,58,138,0.45)",
        "glow-strong": "0 0 34px rgba(59,130,246,0.35)",
        "glow-soft": "0 0 46px rgba(30,58,138,0.30)",
        card: "0 18px 48px -22px rgba(0,0,0,0.8)",
      },
      letterSpacing: {
        brand: "0.22em",
      },
    },
  },
  plugins: [],
};
