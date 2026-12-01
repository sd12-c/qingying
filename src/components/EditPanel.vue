<script setup lang="ts">
import { computed } from "vue";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { useEditorStore, FILTER_PRESETS, type Adjustments } from "../stores/editor";
import { useViewerStore } from "../stores/viewer";
import { saveEdit } from "./save";
import AppIcon from "./AppIcon.vue";

const editor = useEditorStore();
const viewer = useViewerStore();

/** 只收起参数面板，不结束编辑会话（重新展开：I 键 / 编辑工具条「参数」） */
function closePanel() {
  viewer.sidePanelOpen = false;
}

const ADJUST_SLIDERS: {
  key: keyof Adjustments;
  label: string;
  min: number;
  max: number;
  step: number;
  unit: string;
  identity: number;
}[] = [
  { key: "brightness", label: "亮度", min: 0, max: 200, step: 1, unit: "%", identity: 100 },
  { key: "contrast", label: "对比度", min: 0, max: 200, step: 1, unit: "%", identity: 100 },
  { key: "saturate", label: "饱和度", min: 0, max: 200, step: 1, unit: "%", identity: 100 },
  { key: "hue", label: "色相", min: -180, max: 180, step: 1, unit: "°", identity: 0 },
  { key: "sepia", label: "复古", min: 0, max: 100, step: 1, unit: "%", identity: 0 },
  { key: "grayscale", label: "黑白", min: 0, max: 100, step: 1, unit: "%", identity: 0 },
  { key: "temp", label: "色温", min: -100, max: 100, step: 1, unit: "", identity: 0 },
  { key: "tint", label: "色调", min: -100, max: 100, step: 1, unit: "", identity: 0 },
  { key: "sharpen", label: "锐化", min: 0, max: 100, step: 1, unit: "%", identity: 0 },
];

const CROP_RATIOS = [
  { id: "free", label: "自由" },
  { id: "1:1", label: "1:1" },
  { id: "4:3", label: "4:3" },
  { id: "3:2", label: "3:2" },
  { id: "16:9", label: "16:9" },
];

const SHAPE_TOOLS = [
  { id: "pen", label: "画笔", icon: "pen" },
  { id: "line", label: "直线", icon: "arrowRight" },
  { id: "arrow", label: "箭头", icon: "arrowUp" },
  { id: "rect", label: "矩形", icon: "square" },
  { id: "ellipse", label: "椭圆", icon: "circle" },
  { id: "text", label: "文字", icon: "type" },
] as const;

const PRESET_COLORS = ["#E8524B", "#F5A623", "#F8E71C", "#7ED321", "#4A90E2", "#9013FE", "#FFFFFF", "#101010"];
const POSITIONS = ["tl", "tc", "tr", "ml", "mc", "mr", "bl", "bc", "br", "tile"];
const POS_LABEL: Record<string, string> = {
  tl: "左上", tc: "上中", tr: "右上", ml: "左中", mc: "居中", mr: "右中",
  bl: "左下", bc: "下中", br: "右下", tile: "平铺",
};

const cropSizeText = computed(() => {
  const c = editor.crop;
  if (!c) return "未设置裁剪框";
  return `${Math.round(c.w)} × ${Math.round(c.h)} px`;
});

async function pickWatermarkImage() {
  const p = await openFileDialog({
    multiple: false,
    filters: [{ name: "图片水印", extensions: ["png", "jpg", "jpeg", "webp"] }],
  });
  if (typeof p === "string") {
    editor.watermark.image = p;
    editor.watermark.enabled = true;
  }
}
</script>

<template>
  <aside
    class="glass z-50 flex h-full w-[320px] shrink-0 flex-col border-l border-white/10 shadow-2xl shadow-black/40"
  >
    <header class="flex h-12 shrink-0 items-center justify-between gap-2 border-b border-white/10 px-4">
      <div class="flex items-center gap-2">
        <AppIcon name="edit" :size="15" />
        <span class="text-[11px] font-medium uppercase tracking-[0.2em] text-neutral-300">编辑参数</span>
      </div>
      <div class="flex shrink-0 items-center gap-1">
        <button
          class="rounded-lg px-2 py-1 text-[11px] text-neutral-500 transition-colors hover:bg-white/10 hover:text-neutral-200"
          title="退出整次编辑并放弃修改 (Esc)"
          @click="editor.cancelEdit()"
        >
          退出编辑
        </button>
        <button
          class="rounded-lg p-1.5 text-neutral-500 transition-colors hover:bg-white/10 hover:text-neutral-200"
          title="关闭参数面板，编辑会话保留 (I 重新展开)"
          @click="closePanel()"
        >
          <AppIcon name="x" :size="14" />
        </button>
      </div>
    </header>

    <div class="min-h-0 flex-1 overflow-y-auto px-4 py-4">
      <!-- ============ 调色 ============ -->
      <template v-if="editor.mode === 'adjust'">
        <div class="mb-3 flex items-center justify-between">
          <h3 class="qy-section-title !mb-0">基础调色</h3>
          <button class="text-[11px] text-accent-light hover:opacity-70" @click="editor.resetAdjust()">重置</button>
        </div>
        <div class="space-y-3.5">
          <div v-for="s in ADJUST_SLIDERS" :key="s.key">
            <div class="mb-1 flex items-center justify-between text-[11px]">
              <span class="text-neutral-400">{{ s.label }}</span>
              <span class="tabular-nums" :class="editor.adjust[s.key] !== s.identity ? 'text-accent-light' : 'text-neutral-600'">
                {{ editor.adjust[s.key] }}{{ s.unit }}
              </span>
            </div>
            <input
              v-model.number="editor.adjust[s.key]"
              class="qy-range w-full"
              type="range"
              :min="s.min"
              :max="s.max"
              :step="s.step"
            />
          </div>
        </div>
        <p class="mt-4 rounded-lg bg-white/5 px-3 py-2 text-[10px] leading-relaxed text-neutral-500">
          色温 / 色调 / 锐化在导出时由 Rust 精确处理，预览为近似效果。
        </p>
      </template>

      <!-- ============ 滤镜 ============ -->
      <template v-else-if="editor.mode === 'filter'">
        <h3 class="qy-section-title">预设滤镜（{{ FILTER_PRESETS.length - 1 }} 款）</h3>
        <div class="grid grid-cols-3 gap-1.5">
          <button
            v-for="p in FILTER_PRESETS"
            :key="p.id"
            class="qy-chip !px-1 text-center"
            :class="{ 'qy-chip-on': editor.filterId === p.id }"
            @click="editor.filterId = p.id"
          >
            {{ p.name }}
          </button>
        </div>
        <div class="mt-5">
          <div class="mb-1.5 flex items-center justify-between text-[11px]">
            <span class="text-neutral-400">滤镜强度</span>
            <span class="tabular-nums text-accent-light">{{ editor.filterIntensity }}%</span>
          </div>
          <input
            v-model.number="editor.filterIntensity"
            class="qy-range w-full"
            type="range"
            min="0"
            max="100"
            step="1"
          />
        </div>
        <button class="qy-btn qy-btn-ghost mt-5 w-full" @click="editor.filterId = 'none'; editor.filterIntensity = 100">
          <AppIcon name="refresh" :size="14" /> 恢复原图
        </button>
      </template>

      <!-- ============ 裁剪 ============ -->
      <template v-else-if="editor.mode === 'crop'">
        <h3 class="qy-section-title">裁剪与矫正</h3>
        <p class="mb-3 text-[11px] leading-relaxed text-neutral-500">
          在画布上拖拽绘制裁剪框，拖动边框或四角手柄调整；下方选择固定比例。
        </p>
        <label class="qy-label">固定比例</label>
        <div class="mb-4 grid grid-cols-5 gap-1.5">
          <button
            v-for="r in CROP_RATIOS"
            :key="r.id"
            class="qy-chip !px-1 text-center"
            :class="{ 'qy-chip-on': editor.cropRatio === r.id }"
            @click="editor.cropRatio = r.id"
          >
            {{ r.label }}
          </button>
        </div>
        <div class="qy-card mb-4 text-[11px] text-neutral-400">
          当前裁剪区域：<span class="text-accent-light">{{ cropSizeText }}</span>
        </div>
        <div class="flex gap-2">
          <button class="qy-btn qy-btn-ghost flex-1" @click="editor.crop = null">清除裁剪</button>
          <button class="qy-btn qy-btn-primary flex-1" @click="editor.mode = 'adjust'">完成裁剪</button>
        </div>
      </template>

      <!-- ============ 标注 ============ -->
      <template v-else-if="editor.mode === 'annotate'">
        <h3 class="qy-section-title">标注工具</h3>
        <div class="mb-4 grid grid-cols-3 gap-1.5">
          <button
            v-for="t in SHAPE_TOOLS"
            :key="t.id"
            class="qy-chip flex items-center justify-center gap-1.5 !px-1"
            :class="{ 'qy-chip-on': editor.shapeTool === t.id }"
            @click="editor.shapeTool = t.id"
          >
            <AppIcon :name="t.icon" :size="13" />{{ t.label }}
          </button>
        </div>

        <label class="qy-label">颜色</label>
        <div class="mb-4 flex items-center gap-2">
          <input v-model="editor.shapeColor" type="color" class="qy-input h-9 w-14 shrink-0" />
          <div class="flex flex-1 flex-wrap gap-1.5">
            <button
              v-for="c in PRESET_COLORS"
              :key="c"
              class="h-5 w-5 rounded-full border border-white/20 transition-transform hover:scale-110"
              :style="{ background: c }"
              :title="c"
              @click="editor.shapeColor = c"
            />
          </div>
        </div>

        <div class="mb-4">
          <div class="mb-1.5 flex items-center justify-between text-[11px]">
            <span class="text-neutral-400">线条粗细</span>
            <span class="tabular-nums text-accent-light">{{ editor.shapeWidth }} px</span>
          </div>
          <input v-model.number="editor.shapeWidth" class="qy-range w-full" type="range" min="1" max="24" step="1" />
        </div>

        <div class="mb-4">
          <label class="qy-label">文字标注</label>
          <p class="text-[10px] leading-relaxed text-neutral-500">
            选择「文字」工具后在画布上点击，输入内容并回车即可放置；字号按图片高度自适应。
          </p>
        </div>

        <div class="flex gap-2">
          <button class="qy-btn qy-btn-ghost flex-1" :disabled="!editor.shapes.length" @click="editor.undoShape()">
            撤销
          </button>
          <button class="qy-btn qy-btn-ghost flex-1" :disabled="!editor.shapes.length" @click="editor.clearShapes()">
            清空
          </button>
        </div>
        <p class="mt-3 text-[10px] text-neutral-600">已绘制 {{ editor.shapes.length }} 个标注</p>
      </template>

      <!-- ============ 水印 ============ -->
      <template v-else-if="editor.mode === 'watermark'">
        <div class="mb-4 flex items-center justify-between">
          <h3 class="qy-section-title !mb-0">水印</h3>
          <label class="qy-check">
            <input v-model="editor.watermark.enabled" type="checkbox" class="accent-accent" />
            启用水印
          </label>
        </div>

        <div :class="{ 'pointer-events-none opacity-40': !editor.watermark.enabled }">
          <label class="qy-label">文字内容</label>
          <input v-model="editor.watermark.text" class="qy-input mb-3" placeholder="输入水印文字" />

          <label class="qy-label">图片水印（优先于文字）</label>
          <div class="mb-3 flex gap-2">
            <input
              :value="editor.watermark.image || '未选择图片'"
              class="qy-input flex-1"
              readonly
              :title="editor.watermark.image || ''"
            />
            <button class="qy-btn qy-btn-ghost shrink-0 !px-3" @click="pickWatermarkImage">选择</button>
            <button
              v-if="editor.watermark.image"
              class="qy-btn qy-btn-ghost shrink-0 !px-3"
              title="清除图片水印"
              @click="editor.watermark.image = null"
            >
              <AppIcon name="x" :size="13" />
            </button>
          </div>

          <label class="qy-label">位置</label>
          <div class="mb-4 grid grid-cols-5 gap-1.5">
            <button
              v-for="p in POSITIONS"
              :key="p"
              class="qy-chip !px-1 text-center"
              :class="{ 'qy-chip-on': editor.watermark.position === p }"
              @click="editor.watermark.position = p"
            >
              {{ POS_LABEL[p] }}
            </button>
          </div>

          <div class="mb-3 grid grid-cols-2 gap-3">
            <div>
              <div class="mb-1 flex justify-between text-[11px]">
                <span class="text-neutral-400">透明度</span><span class="text-accent-light">{{ Math.round(editor.watermark.opacity * 100) }}%</span>
              </div>
              <input v-model.number="editor.watermark.opacity" class="qy-range" type="range" min="0" max="1" step="0.05" />
            </div>
            <div>
              <div class="mb-1 flex justify-between text-[11px]">
                <span class="text-neutral-400">文字大小</span><span class="text-accent-light">{{ Math.round(editor.watermark.fontRatio * 100) }}%</span>
              </div>
              <input v-model.number="editor.watermark.fontRatio" class="qy-range" type="range" min="0.01" max="0.15" step="0.005" />
            </div>
            <div>
              <div class="mb-1 flex justify-between text-[11px]">
                <span class="text-neutral-400">边距</span><span class="text-accent-light">{{ Math.round(editor.watermark.margin * 100) }}%</span>
              </div>
              <input v-model.number="editor.watermark.margin" class="qy-range" type="range" min="0" max="0.2" step="0.01" />
            </div>
            <div>
              <div class="mb-1 flex justify-between text-[11px]">
                <span class="text-neutral-400">图片宽度</span><span class="text-accent-light">{{ Math.round(editor.watermark.imageScale * 100) }}%</span>
              </div>
              <input v-model.number="editor.watermark.imageScale" class="qy-range" type="range" min="0.05" max="1" step="0.05" />
            </div>
          </div>

          <label class="qy-label">文字颜色</label>
          <input v-model="editor.watermark.color" type="color" class="qy-input h-9 w-20" />
        </div>
      </template>
    </div>

    <footer class="shrink-0 border-t border-white/10 px-4 py-3">
      <button class="qy-btn qy-btn-primary w-full" :disabled="!editor.isDirty || editor.saving" @click="saveEdit">
        <AppIcon name="download" :size="14" />
        {{ editor.saving ? "保存中…" : "保存编辑结果 (Ctrl+S)" }}
      </button>
    </footer>
  </aside>
</template>
