import { defineStore } from "pinia";
import { useViewerStore } from "./viewer";

// ============ 类型 ============

export interface Shape {
  kind: "rect" | "ellipse" | "arrow" | "line" | "pen" | "text";
  points: [number, number][];
  color: string;
  width: number;
  text?: string;
  fontSize?: number;
}

export interface Adjustments {
  brightness: number; // %，100 = 原始
  contrast: number;
  saturate: number;
  hue: number; // 度
  sepia: number; // %
  grayscale: number; // %
  temp: number; // -100..100
  tint: number;
  sharpen: number; // 0..100（无 CSS 预览，导出生效）
}

export const DEFAULT_ADJUST: Adjustments = {
  brightness: 100,
  contrast: 100,
  saturate: 100,
  hue: 0,
  sepia: 0,
  grayscale: 0,
  temp: 0,
  tint: 0,
  sharpen: 0,
};

export interface WatermarkSettings {
  text: string;
  image: string | null;
  position: string; // tl tc tr ml mc mr bl bc br tile
  opacity: number; // 0..1
  color: string;
  fontSize: number; // 相对图片高度的千分比换算到像素
  fontRatio: number; // 0.01..0.15
  margin: number; // 0..0.2
  imageScale: number; // 0.05..1
}

export interface CropRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type EditMode = null | "adjust" | "crop" | "filter" | "annotate" | "watermark";

// ============ 滤镜预设（参数为 100% 强度时的目标值） ============

export interface FilterPreset {
  id: string;
  name: string;
  /** identity → 目标值 线性插值 */
  params: Partial<Record<keyof Adjustments, number>>;
}

export const FILTER_PRESETS: FilterPreset[] = [
  { id: "none", name: "原图", params: {} },
  { id: "japanese", name: "日系清透", params: { brightness: 106, saturate: 90, contrast: 95 } },
  { id: "vintage", name: "复古暖调", params: { sepia: 45, contrast: 105, brightness: 102 } },
  { id: "bw-classic", name: "黑白经典", params: { grayscale: 100, contrast: 110 } },
  { id: "bw-hard", name: "黑白硬调", params: { grayscale: 100, contrast: 135, brightness: 95 } },
  { id: "film", name: "胶片", params: { sepia: 25, saturate: 85, contrast: 115, brightness: 97 } },
  { id: "cool", name: "冷调蓝调", params: { saturate: 85, hue: -12, brightness: 103 } },
  { id: "sunny", name: "暖阳", params: { saturate: 115, brightness: 105, sepia: 12 } },
  { id: "vivid", name: "高饱和", params: { saturate: 145, contrast: 105 } },
  { id: "faded", name: "褪色", params: { saturate: 70, contrast: 90, brightness: 108 } },
  { id: "bright", name: "明快", params: { brightness: 112, contrast: 105, saturate: 110 } },
  { id: "dim", name: "暗调", params: { brightness: 88, contrast: 112, saturate: 95 } },
  { id: "cream", name: "奶油", params: { brightness: 105, saturate: 92, sepia: 10, contrast: 95 } },
  { id: "cyber", name: "赛博", params: { hue: 160, saturate: 130 } },
  { id: "oldphoto", name: "旧照片", params: { sepia: 70, contrast: 110, brightness: 93 } },
  { id: "gray-cold", name: "清冷灰", params: { grayscale: 35, brightness: 105, saturate: 80 } },
  { id: "peach", name: "蜜桃", params: { saturate: 110, brightness: 104, hue: 8 } },
  { id: "teal-orange", name: "青橙影调", params: { contrast: 120, saturate: 110, hue: -8 } },
  { id: "misty", name: "薄雾", params: { contrast: 85, brightness: 110, saturate: 85 } },
  { id: "bw-soft", name: "极简淡黑", params: { grayscale: 100, contrast: 92, brightness: 106 } },
];

function identityOf(key: keyof Adjustments): number {
  switch (key) {
    case "brightness":
    case "contrast":
    case "saturate":
      return 100;
    default:
      return 0;
  }
}

/** 按强度插值出滤镜的实际参数 */
function presetParams(preset: FilterPreset, intensity: number): Partial<Adjustments> {
  const out: Partial<Adjustments> = {};
  const k = intensity / 100;
  for (const [key, target] of Object.entries(preset.params) as [keyof Adjustments, number][]) {
    const id0 = identityOf(key);
    out[key] = id0 + (target - id0) * k;
  }
  return out;
}

export const useEditorStore = defineStore("editor", {
  state: () => ({
    editing: false,
    mode: null as EditMode,

    adjust: { ...DEFAULT_ADJUST },
    filterId: "none",
    filterIntensity: 100,

    crop: null as CropRect | null,
    cropRatio: "free",

    shapes: [] as Shape[],
    shapeTool: "pen" as Shape["kind"],
    shapeColor: "#E8524B",
    shapeWidth: 4,
    textInput: null as null | { x: number; y: number; value: string },

    watermark: {
      enabled: false,
      text: "清映水印",
      image: null as string | null,
      position: "br",
      opacity: 0.35,
      color: "#FFFFFF",
      fontRatio: 0.05,
      margin: 0.04,
      imageScale: 0.2,
    } as WatermarkSettings & { enabled: boolean },

    /** 编辑基础变换：编辑模式所见即所得，不继承浏览时的视觉旋转 */
    baseRotate: 0,
    baseFlipH: false,
    baseFlipV: false,
    /** 退出编辑时恢复的浏览变换 */
    savedRotate: 0,
    savedFlipH: false,
    savedFlipV: false,

    saving: false,
  }),

  getters: {
    isDirty(state): boolean {
      const adj = state.adjust;
      const adjDirty =
        adj.brightness !== 100 ||
        adj.contrast !== 100 ||
        adj.saturate !== 100 ||
        adj.hue !== 0 ||
        adj.sepia !== 0 ||
        adj.grayscale !== 0 ||
        adj.temp !== 0 ||
        adj.tint !== 0 ||
        adj.sharpen !== 0;
      return (
        adjDirty ||
        state.filterId !== "none" ||
        state.crop !== null ||
        state.shapes.length > 0 ||
        state.watermark.enabled
      );
    },

    /** 当前预览 CSS filter（调色 × 滤镜合并） */
    cssFilter(state): string {
      const preset = FILTER_PRESETS.find((p) => p.id === state.filterId) || FILTER_PRESETS[0];
      const pp = presetParams(preset, state.filterIntensity);
      const a = state.adjust;
      const merge = (key: keyof Adjustments, mult = true): number => {
        const pv = (pp[key] as number | undefined) ?? identityOf(key);
        const av = a[key] as number;
        if (mult) return (pv / 100) * (av / 100) * 100;
        return pv + av; // 度数/百分比相加（hue）；sepia 等饱和式相加裁剪
      };
      // 与 Rust ColorMatrix::to_matrix 的应用顺序保持一致：
      // grayscale → sepia → hue → saturate → contrast → brightness
      const f: string[] = [];
      const gr = Math.min(1, Math.max(0, ((pp.grayscale ?? 0) + a.grayscale) / 100));
      if (gr > 0) f.push(`grayscale(${gr.toFixed(3)})`);
      const sep = Math.min(1, Math.max(0, ((pp.sepia ?? 0) + a.sepia) / 100));
      if (sep > 0) f.push(`sepia(${sep.toFixed(3)})`);
      const h = (pp.hue ?? 0) + a.hue;
      if (h !== 0) f.push(`hue-rotate(${h.toFixed(1)}deg)`);
      const s = merge("saturate") / 100;
      if (s !== 1) f.push(`saturate(${s.toFixed(3)})`);
      const c = merge("contrast") / 100;
      if (c !== 1) f.push(`contrast(${c.toFixed(3)})`);
      const b = merge("brightness") / 100;
      if (b !== 1) f.push(`brightness(${b.toFixed(3)})`);
      return f.join(" ");
    },

    /** 色温/色调叠加层样式（仅预览，导出在 Rust 精确处理） */
    tempTintStyle(state): Record<string, string> | null {
      const { temp, tint } = state.adjust;
      if (temp === 0 && tint === 0) return null;
      const layers: string[] = [];
      if (temp > 0) layers.push(`rgba(255,148,60,${(temp / 100) * 0.32})`);
      else if (temp < 0) layers.push(`rgba(70,140,255,${(-temp / 100) * 0.32})`);
      if (tint > 0) layers.push(`rgba(255,80,220,${(tint / 100) * 0.18})`);
      else if (tint < 0) layers.push(`rgba(90,255,120,${(-tint / 100) * 0.18})`);
      return {
        background: layers.length === 1 ? layers[0] : `linear-gradient(0deg, ${layers.join(",")}, ${layers.join(",")})`,
        mixBlendMode: "overlay",
      };
    },
  },

  actions: {
    /** 重置全部编辑参数（进入编辑 / 放弃编辑时调用） */
    resetSession() {
      this.adjust = { ...DEFAULT_ADJUST };
      this.filterId = "none";
      this.filterIntensity = 100;
      this.crop = null;
      this.cropRatio = "free";
      this.shapes = [];
      this.textInput = null;
      this.watermark.enabled = false;
      this.saving = false;
    },

    /** 初始化默认裁剪框（居中 80%） */
    initCrop() {
      const viewer = useViewerStore();
      if (this.crop || !viewer.imgW || !viewer.imgH) return;
      this.crop = {
        x: Math.round(viewer.imgW * 0.1),
        y: Math.round(viewer.imgH * 0.1),
        w: Math.round(viewer.imgW * 0.8),
        h: Math.round(viewer.imgH * 0.8),
      };
    },

    startEdit() {
      const viewer = useViewerStore();
      if (!viewer.current || viewer.current.type !== "file") return;
      this.resetSession();
      this.editing = true;
      this.mode = "adjust";
      // 记录浏览态变换，退出时恢复；编辑画布以未旋转的原始像素为准，保证标注/裁剪坐标所见即所得
      this.savedRotate = viewer.transform.rotate;
      this.savedFlipH = viewer.transform.flipH;
      this.savedFlipV = viewer.transform.flipV;
      this.baseRotate = 0;
      this.baseFlipH = false;
      this.baseFlipV = false;
      viewer.transform.rotate = 0;
      viewer.transform.flipH = false;
      viewer.transform.flipV = false;
      viewer.fitToViewport();
    },

    cancelEdit() {
      this.exitEdit();
    },

    exitEdit() {
      const viewer = useViewerStore();
      this.resetSession();
      this.editing = false;
      this.mode = null;
      // 恢复进入编辑前的浏览变换
      viewer.transform.rotate = this.savedRotate;
      viewer.transform.flipH = this.savedFlipH;
      viewer.transform.flipV = this.savedFlipV;
      viewer.fitToViewport();
    },

    undoShape() {
      this.shapes.pop();
    },

    clearShapes() {
      this.shapes = [];
    },

    resetAdjust() {
      this.adjust = { ...DEFAULT_ADJUST };
    },

    /** 导出会话（含完整管线参数） */
    buildSession(): object | null {
      const viewer = useViewerStore();
      const cur = viewer.current;
      if (!cur || cur.type !== "file") return null;

      const preset = FILTER_PRESETS.find((p) => p.id === this.filterId) || FILTER_PRESETS[0];
      const pp = presetParams(preset, this.filterIntensity);
      const a = this.adjust;
      const filters = {
        brightness: ((pp.brightness ?? 100) / 100) * (a.brightness / 100),
        contrast: ((pp.contrast ?? 100) / 100) * (a.contrast / 100),
        saturate: ((pp.saturate ?? 100) / 100) * (a.saturate / 100),
        hue: (pp.hue ?? 0) + a.hue,
        sepia: ((((pp.sepia ?? 0) + a.sepia) / 100) as number),
        grayscale: ((pp.grayscale ?? 0) + a.grayscale) / 100,
        temp: a.temp,
        tint: a.tint,
        sharpen: a.sharpen,
      };

      const watermark =
        this.watermark.enabled && (this.watermark.text.trim() !== "" || this.watermark.image)
          ? {
              text: this.watermark.text || null,
              image: this.watermark.image,
              position: this.watermark.position,
              opacity: this.watermark.opacity,
              color: this.watermark.color,
              fontSize: Math.max(8, this.watermark.fontRatio * viewer.imgH),
              margin: this.watermark.margin,
              imageScale: this.watermark.imageScale,
            }
          : null;

      const crop = this.crop
        ? {
            x: Math.round(this.crop.x),
            y: Math.round(this.crop.y),
            w: Math.round(this.crop.w),
            h: Math.round(this.crop.h),
          }
        : null;
      // Rust 管线先裁剪再绘制标注，因此标注坐标需换算到裁剪后坐标系
      const annotations = this.shapes.map((s) =>
        crop
          ? {
              ...s,
              points: s.points.map(([u, v]) => [u - crop.x, v - crop.y] as [number, number]),
            }
          : s
      );

      return {
        path: cur.path,
        crop,
        rotate: 0,
        flipH: false,
        flipV: false,
        filters: this.isDirty ? filters : null,
        watermark,
        annotations,
        output: { dest: "", format: "same", quality: 92 }, // dest 由调用方填写
      };
    },
  },
});
