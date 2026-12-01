# 清映图片查看器（QingYing）

<p align="center">
  <!-- 最新版本 -->
  <img src="https://img.shields.io/github/v/release/sd-12/qingying?label=最新版本&style=flat-square&color=1E3A8A">
  <!-- 总下载量 -->
  <img src="https://img.shields.io/github/downloads/sd-12/qingying/total?label=总下载量&style=flat-square&color=3B82F6">
  <!-- 平台 -->
  <img src="https://img.shields.io/badge/平台-Windows-1A1D22?style=flat-square&logo=windows">
</p>

<p align="center">
  📥 <a href="https://github.com/sd-12/qingying/releases/latest">前往 Releases 下载</a>
</p>
全功能免费 Windows 桌面图片查看与处理工具。
Rust + Tauri 2.0 + Vue 3 + TypeScript + TailwindCSS 3 + Pinia。单文件便携、无广告、无会员。

## 功能清单

### 第一阶段：看图基础

- 单图打开、滚轮以光标为锚点缩放、拖拽平移、90° 旋转、水平/垂直翻转、适应窗口/原始尺寸
- 同文件夹连续浏览（自然排序）+ 底部缩略图胶片栏（滚轮横滑、自动滚到当前项）
- 右侧 EXIF 信息面板：相机/镜头/曝光/光圈/ISO/焦距/GPS + 文件大小、路径、百万像素
- 拖拽打开（文件/文件夹）、Ctrl+V 粘贴截图、全屏沉浸（工具栏自动隐藏、边缘呼出）
- 深色/浅色主题 + 跟随系统自动切换；Mica 风格毛玻璃界面（深黑噪点暗角 + 蓝紫辉光）

### 第二阶段：编辑与批处理

- **图片编辑**：裁剪（8 手柄 + 5 种比例锁定）、9 项调色（亮度/对比度/饱和度/色相/复古/黑白/色温/色调/锐化）、
  20 款预设滤镜（强度可调）、6 种 SVG 标注（画笔/直线/箭头/矩形/椭圆/文字）、
  文字/图片水印（9 宫格位置 + 平铺、透明度、字号、边距、颜色）。全部实时预览，导出由 Rust 精确重算。
- **批量处理**：格式转换、尺寸调整（像素/百分比/等比）、批量重命名（前缀 + 日期 + 序号位数）、
  批量加水印。Rayon 多核并行，实时进度事件，支持取消。
- **格式转换**：长图拼接（纵/横、间距、背景色）、图片转 PDF（A4 / 页面随图、边距）、
  PDF 拆图（提取内嵌 DCTDecode JPEG 与 FlateDecode 像素流）。
- **系统集成**：右键「使用清映查看」+ 打开方式 ProgId（HKCU，无需管理员）、
  命令行参数打开、复制图片到剪贴板、资源管理器定位、默认应用设置引导。
- **性能**：缩略图磁盘缓存（路径 + mtime + 尺寸失效键）、>24MP 大图降采样预览、
  只读文件头获取尺寸、元信息并发拉取、胶片栏懒加载 + 分批并发、异步解码。

## 快捷键

| 按键 | 功能 | 按键 | 功能 |
| --- | --- | --- | --- |
| ← / → | 上一张 / 下一张 | R / L | 右旋 / 左旋（编辑时禁用） |
| 滚轮 | 以光标为中心缩放 | F / Esc | 全屏 / 退出全屏 |
| + / - | 放大 / 缩小 | I | 信息 / 编辑参数面板 |
| 0 / 1 | 适应窗口 / 原始大小 | Del | 从列表移除 |
| E | 进入 / 退出编辑 | 右键 | 快捷菜单 |
| 双击 | 适应/原始切换 | Ctrl+O | 打开图片 |
| Ctrl+V | 粘贴图片 | Ctrl+S | 保存编辑结果 |
| Ctrl+B | 批量处理 | Esc | 关闭对话框 / 退出编辑 / 退出全屏 |

## 开发

```bash
npm install                         # 前端依赖
npm run tauri dev                   # 开发模式（热更新）
npm run build                       # 前端类型检查 + 打包
cargo test --manifest-path src-tauri/Cargo.toml --lib   # 后端自检（4 项）
npm run tauri build -- --no-bundle  # 构建单文件便携版
# 产物: src-tauri/target/release/qingying.exe
```

## 架构

```
前端 Vue 3 + TailwindCSS + Pinia        # 界面、交互、GPU 变换、实时预览
  ├─ TopBar.vue          极简顶栏 + 汉堡菜单（全部功能）
  ├─ ImageCanvas.vue     画布（变换、滤镜预览、水印预览、预览缓存、右键菜单）
  ├─ Filmstrip.vue       胶片栏（缩略图磁盘缓存）
  ├─ SidePanel.vue       EXIF 信息面板
  ├─ EmptyState.vue      空状态页（设计稿风格）
  ├─ EditToolbar.vue     编辑模式工具条
  ├─ EditPanel.vue       编辑参数面板（调色/滤镜/裁剪/标注/水印）
  ├─ CropOverlay.vue     裁剪交互层（8 手柄、比例锁定）
  ├─ AnnotateLayer.vue   SVG 标注层
  ├─ ContextMenu.vue     画布右键菜单
  ├─ BatchDialog.vue     批量处理对话框
  ├─ ToolsDialog.vue     拼接 / 转 PDF / PDF 拆图
  ├─ AssociationDialog.vue  系统集成与缓存
  ├─ GlassDialog.vue / Toast.vue  通用浮层
  └─ stores/{viewer,editor,ui,toast}.ts
Tauri IPC（命令 + batch-progress 事件）
Rust 后端 src-tauri/src/
  ├─ lib.rs           EXIF / 文件信息 / 目录列表 / export_edited / 命令注册
  ├─ image_engine.rs  W3C 颜色矩阵、调色、锐化、裁剪、旋转翻转、水印、标注、文字渲染、编码
  ├─ batch.rs         Rayon 并行批量处理 + 长图拼接
  ├─ pdf_ops.rs       自写 PDF 1.4 writer（JPEG 直嵌）+ PDF 字节流拆图
  ├─ thumbs.rs        缩略图缓存 / 大图预览 / 只读尺寸
  ├─ system.rs        剪贴板、注册表关联、启动参数、资源管理器
  └─ selftest.rs      自检测试
```

### 关键实现

- **所见即所得的编辑坐标**：进入编辑时清除浏览态的视觉旋转，裁剪/标注统一使用原图像素坐标；
  导出会话自动把标注坐标平移到裁剪后坐标系，保证与预览一致。
- **滤镜一致性**：前端 CSS filter 顺序与 Rust `ColorMatrix::to_matrix` 的矩阵乘法顺序
  （grayscale → sepia → hue → saturate → contrast → brightness）严格对齐；
  色温/色调/锐化由 Rust 逐像素处理。
- **PDF 自写实现**：不依赖 printpdf（其 image 0.24 与项目 image 0.25 冲突）与 pdf crate
  （XObject 私有）。输出标准 PDF 1.4 + xref 表，JPEG 流原样嵌入；拆图用字节流扫描。
- **文字渲染**：`ab_glyph` + Windows 系统字体（微软雅黑/宋体/黑体），`OnceLock` 缓存字体字节。

### 已知限制

- PDF 拆图仅提取内嵌图片流；纯矢量绘制或使用对象流/交叉引用流的 PDF 无法提取。
- RAW / PSD / HEIC 等格式依赖 WebView2 与系统解码器；Rust 侧导出管线按 `image` crate 支持的格式处理。
- 文件关联写入 HKCU，移动便携版 exe 后需重新注册一次。

## 后续阶段

高级工具集（图片分割、色彩提取、二维码、证件照排版、取色器）、动图导出、PDF 合并等。
