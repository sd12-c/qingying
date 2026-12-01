import { defineStore } from "pinia";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";

export interface ImageItem {
  name: string;
  path: string;
  type: "file" | "clipboard";
}

export interface ExifInfo {
  make?: string | null;
  model?: string | null;
  lens?: string | null;
  dateTime?: string | null;
  exposureTime?: string | null;
  fNumber?: string | null;
  iso?: number | null;
  focalLength?: string | null;
  focalLength35mm?: string | null;
  orientation?: number | null;
  software?: string | null;
  gps?: string | null;
}

export interface FileInfo {
  size: number;
  modified?: number | null;
  created?: number | null;
}

export interface Transform {
  scale: number;
  x: number;
  y: number;
  rotate: number; // 度，顺时针
  flipH: boolean;
  flipV: boolean;
}

const MIN_SCALE = 0.02;
const MAX_SCALE = 50;

function identityTransform(): Transform {
  return { scale: 1, x: 0, y: 0, rotate: 0, flipH: false, flipV: false };
}

export const useViewerStore = defineStore("viewer", {
  state: () => ({
    /** 当前文件夹内的图片列表 */
    images: [] as ImageItem[],
    currentIndex: -1,
    /** 粘贴的剪贴板图片 blob URL（仅当当前项为 clipboard 类型时使用） */
    clipboardUrl: null as string | null,

    transform: identityTransform(),

    /** 画布视口尺寸（由 Canvas 组件上报） */
    viewportW: 800,
    viewportH: 600,

    /** 当前图片原始尺寸 */
    imgW: 0,
    imgH: 0,

    exif: null as ExifInfo | null,
    fileInfo: null as FileInfo | null,

    // UI 状态
    sidePanelOpen: false,
    filmstripVisible: true,
    fullscreen: false,
    /** 主题：dark / light / auto（跟随系统） */
    theme: (localStorage.getItem("qingying-theme") as "dark" | "light" | "auto") || "dark",
    /** auto 模式下解析出的实际主题 */
    resolvedTheme: "dark" as "dark" | "light",

    /** 首次加载提示 */
    loading: false,

    /** 拖拽文件悬停于窗口时的提示态 */
    dragHover: false,

    /** 覆盖保存后刷新显示用的 key（拼到 URL 上破坏缓存） */
    reloadKey: 0,
  }),

  getters: {
    current(state): ImageItem | null {
      return state.currentIndex >= 0 && state.currentIndex < state.images.length
        ? state.images[state.currentIndex]
        : null;
    },
    /** 当前图片的可渲染 URL */
    currentUrl(state): string | null {
      const cur = state.images[state.currentIndex];
      if (!cur) return null;
      if (cur.type === "clipboard") return state.clipboardUrl;
      const url = convertFileSrc(cur.path);
      return state.reloadKey > 0 ? `${url}?r=${state.reloadKey}` : url;
    },
    hasImages: (s) => s.images.length > 0,
    /** 显示尺寸（考虑旋转后宽高互换） */
    displayW(state): number {
      return Math.abs(state.transform.rotate % 180) === 90 ? state.imgH : state.imgW;
    },
    displayH(state): number {
      return Math.abs(state.transform.rotate % 180) === 90 ? state.imgW : state.imgH;
    },
    scalePercent(state): string {
      return `${Math.round(state.transform.scale * 100)}%`;
    },
  },

  actions: {
    // ---------- 打开与浏览 ----------
    async openPath(target: string) {
      this.loading = true;
      try {
        const items = await invoke<ImageItem[]>("list_images_in_folder", { target });
        if (items.length === 0) return;
        this.images = items;
        this.clipboardUrl = null;
        const idx = Math.max(
          0,
          items.findIndex((it) => it.path === target)
        );
        this.currentIndex = idx;
        await this.loadMeta();
      } finally {
        this.loading = false;
      }
    },

    async openFolder(folder: string) {
      await this.openPath(folder);
    },

    setClipboardImage(blobUrl: string, name: string) {
      this.images = [{ name, path: "", type: "clipboard" }];
      this.clipboardUrl = blobUrl;
      this.currentIndex = 0;
      this.exif = null;
      this.fileInfo = null;
    },

    async loadMeta() {
      const cur = this.current;
      if (!cur || cur.type === "clipboard") {
        this.exif = null;
        this.fileInfo = null;
        return;
      }
      const path = cur.path;
      // 并行拉取 EXIF 与文件信息
      const [exif, info] = await Promise.all([
        invoke<ExifInfo>("read_exif", { path }).catch(() => null),
        invoke<FileInfo>("get_file_info", { path }).catch(() => null),
      ]);
      // 防止竞态：仅当仍是同一张图时写入
      if (this.current?.path === path) {
        this.exif = exif;
        this.fileInfo = info;
      }
    },

    select(index: number) {
      if (index < 0 || index >= this.images.length || index === this.currentIndex) return;
      this.currentIndex = index;
      this.loadMeta();
    },

    next() {
      if (this.images.length === 0) return;
      this.select((this.currentIndex + 1) % this.images.length);
    },

    prev() {
      if (this.images.length === 0) return;
      this.select((this.currentIndex - 1 + this.images.length) % this.images.length);
    },

    /** 从浏览列表移除当前图（不删除磁盘文件） */
    removeCurrent() {
      if (this.images.length === 0) return;
      this.images.splice(this.currentIndex, 1);
      if (this.images.length === 0) {
        this.currentIndex = -1;
        this.clipboardUrl = null;
        this.exif = null;
        this.fileInfo = null;
        return;
      }
      this.currentIndex = Math.min(this.currentIndex, this.images.length - 1);
      this.loadMeta();
    },

    // ---------- 变换操作 ----------
    resetTransform() {
      this.transform = identityTransform();
    },

    /** 图片加载完成后记录尺寸并自适应窗口 */
    onImageLoaded(w: number, h: number) {
      this.imgW = w;
      this.imgH = h;
      this.fitToViewport();
    },

    fitToViewport() {
      const dw = this.displayW;
      const dh = this.displayH;
      if (!dw || !dh) return;
      const pad = 24;
      const scale = Math.min(
        (this.viewportW - pad) / dw,
        (this.viewportH - pad) / dh
      );
      this.transform.scale = Math.min(Math.max(scale, MIN_SCALE), MAX_SCALE);
      this.transform.x = 0;
      this.transform.y = 0;
    },

    actualSize() {
      this.transform.scale = 1;
      this.transform.x = 0;
      this.transform.y = 0;
    },

    /** 以画布中心为锚点缩放 */
    zoomByFactor(factor: number) {
      this.zoomAt(factor, 0, 0);
    },

    /** 以 (cx, cy)（相对画布中心的坐标）为锚点缩放
     *  数学推导：屏幕位置 = C + t + s·R·u，锚点不动时 t' = m - (s'/s)(m - t)
     *  均匀缩放与旋转/翻转可交换，因此公式与旋转无关 */
    zoomAt(factor: number, cx: number, cy: number) {
      const s = this.transform.scale;
      const s2 = Math.min(Math.max(s * factor, MIN_SCALE), MAX_SCALE);
      const k = s2 / s;
      this.transform.x = cx - k * (cx - this.transform.x);
      this.transform.y = cy - k * (cy - this.transform.y);
      this.transform.scale = s2;
    },

    /** 视口尺寸变化时，若处于适应状态则重新适配 */
    onViewportResize(w: number, h: number) {
      this.viewportW = w;
      this.viewportH = h;
    },

    rotateBy(deg: number) {
      this.transform.rotate = (this.transform.rotate + deg + 360) % 360;
    },

    toggleFlipH() {
      this.transform.flipH = !this.transform.flipH;
    },

    toggleFlipV() {
      this.transform.flipV = !this.transform.flipV;
    },

    // ---------- UI 状态 ----------
    toggleSidePanel() {
      this.sidePanelOpen = !this.sidePanelOpen;
    },
    toggleFilmstrip() {
      this.filmstripVisible = !this.filmstripVisible;
    },
    setFullscreen(v: boolean) {
      this.fullscreen = v;
    },

    /** 覆盖保存后刷新显示与元信息（URL 加 key 破坏 WebView 缓存） */
    reloadCurrent() {
      this.reloadKey++;
      this.loadMeta();
    },

    // ---------- 主题（深 / 浅 / 跟随系统） ----------
    applyTheme() {
      const dark =
        this.theme === "auto"
          ? window.matchMedia("(prefers-color-scheme: dark)").matches
          : this.theme === "dark";
      this.resolvedTheme = dark ? "dark" : "light";
      document.documentElement.classList.toggle("dark", dark);
    },

    initTheme() {
      const saved = localStorage.getItem("qingying-theme");
      if (saved === "dark" || saved === "light" || saved === "auto") this.theme = saved;
      this.applyTheme();
      // 系统主题变化时，仅 auto 模式跟随
      const mq = window.matchMedia("(prefers-color-scheme: dark)");
      mq.addEventListener("change", () => {
        if (this.theme === "auto") this.applyTheme();
      });
    },

    setTheme(v: "dark" | "light" | "auto") {
      this.theme = v;
      localStorage.setItem("qingying-theme", v);
      this.applyTheme();
    },

    toggleTheme() {
      const order: Array<"dark" | "light" | "auto"> = ["dark", "light", "auto"];
      this.setTheme(order[(order.indexOf(this.theme) + 1) % order.length]);
    },
  },
});
