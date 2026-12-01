# 清映品牌规范 · 落地约定（v1）

本文件记录界面中已经落地的品牌 token 与用法，后续改动请以此为准。

## 1. 核心符号

- 结构：**双矩形反射结构 + 中心光点**（取景框 + 轻微倾斜错位的反射片 + 光点）
- 组件：`src/components/BrandMark.vue`
  - `tone="brand"`：深色底（银灰框 + 靛蓝反射片 + 白光点）
  - `tone="ink"`：浅色底（深靛蓝框 + 靛蓝反射片）
  - `tone="reverse"`：深靛蓝 / 银灰底上的反白版
  - `tone="mono"`：单色 `currentColor`
- 使用位置：**顶栏 = 主符号 + 清映**；**启动页 / 空状态 = 主符号 + 中文名 + 英文副标**；安装图标只用符号。
- 约束：不加复杂阴影、渐变发光、拉伸变形；最小使用尺寸 24px，周围留白 ≥ 符号高度的 1/4。
  小尺寸（≤32px）下光点会自动放大，保证 24px 仍可辨认。

## 2. 色板（Tailwind token）

| 品牌名 | 色值 | token | 用途 |
| --- | --- | --- | --- |
| 冷黑 | `#0B0D10` | `base.void` / `base.deep` / `neutral-950` | 主背景 |
| 石墨灰 | `#1A1D22` | `base.panel` / `neutral-800` | 面板、卡片、玻璃层 |
| 银灰 | `#B8C2CC` | `accent` 外的 `neutral-300` | 正文、辅助文字、线条 |
| 深靛蓝 | `#1E3A8A` | `accent.DEFAULT` | 主强调、品牌按钮 |
| 靛蓝光 | `#3B82F6` | `accent.light` | 焦点、高光、hover |
| 深靛蓝-按 | `#16306F` | `accent.deep` | 浅色主题文字 / 按压态 |

- 中性色阶已整体替换为品牌灰阶（`tailwind.config.js`），组件里的 `neutral-*` 自动生效。
- 不再混用普通蓝、青、绿；语义色（错误红、成功绿）仅用于状态提示与标注内容。

## 3. 字体

- 中文：思源黑体 / Noto Sans SC（本机已装 `NotoSansSC-VF`），回退微软雅黑
- 英文：Inter → Segoe UI
- 字重：品牌名 600，正文 400，标签 500
- `font-serif` 已映射到同一套无衬线字体，避免历史类名回退到衬线

## 4. 应用图标

`scripts/gen-icons.py` 生成三版图标（深靛蓝底 / 冷黑底 / 银灰底）以及 Tauri 所需的
全部尺寸与 `icon.ico` / `icon.icns`：

```bash
python scripts/gen-icons.py
```

- 默认打包使用**深靛蓝底**（品牌感最强）
- 三版预览在 `public/brand/icon-{indigo,black,silver}.png`
- 生成脚本同时输出 `../brand-preview.png` 并排预览

## 5. 打包提醒

工作区目录被 DSH 沙箱标记为 Low 完整性，新生成的 exe 会继承该标签；Windows 会按
`min(用户完整性, 文件完整性)` 创建进程，导致应用以 Low 权限运行、**写不了
`%LOCALAPPDATA%`，WebView2 初始化失败（窗口闪退）**。

因此打包必须使用 `scripts/build-release.ps1`（会执行
`icacls <exe> /setintegritylevel Medium`），不要手工复制 exe 交付。
