<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { useViewerStore } from "../stores/viewer";
import { useUiStore } from "../stores/ui";
import { useToastStore } from "../stores/toast";
import GlassDialog from "./GlassDialog.vue";
import AppIcon from "./AppIcon.vue";

const viewer = useViewerStore();
const ui = useUiStore();
const toast = useToastStore();

const IMAGE_FILTERS = [
  { name: "图片文件", extensions: ["jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff"] },
];

function defaultOutDir(): string {
  const p = viewer.current?.path || "";
  const i = Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/"));
  const base = i > 0 ? p.slice(0, i) : "";
  return base ? `${base}\\qingying_output` : "qingying_output";
}

const files = ref<string[]>(viewer.images.filter((f) => f.type === "file").map((f) => f.path));
const outDir = ref(defaultOutDir());
const format = ref("keep");
const quality = ref(90);

const resizeOn = ref(false);
const resizeMode = ref("pixels");
const resizeW = ref(1920);
const resizeH = ref(1080);
const keepAspect = ref(true);
const percent = ref(50);

const renameOn = ref(false);
const renamePrefix = ref("IMG_");
const renameDate = ref(false);
const renameStart = ref(1);
const renamePad = ref(3);

const wmOn = ref(false);
const wmText = ref("清映");
const wmPosition = ref("br");
const wmOpacity = ref(0.35);
const wmColor = ref("#FFFFFF");
const wmFontRatio = ref(0.04);

interface Progress {
  done: number;
  total: number;
  current: string;
  success: boolean;
  message: string;
  finished: boolean;
}
const progress = ref<Progress | null>(null);
const resultText = ref("");
let unlisten: (() => void) | null = null;

onMounted(async () => {
  unlisten = await listen<Progress>("batch-progress", (e) => {
    progress.value = e.payload;
  });
});
onBeforeUnmount(() => unlisten?.());

const POSITIONS = [
  { id: "tl", label: "左上" }, { id: "tc", label: "上中" }, { id: "tr", label: "右上" },
  { id: "ml", label: "左中" }, { id: "mc", label: "居中" }, { id: "mr", label: "右中" },
  { id: "bl", label: "左下" }, { id: "bc", label: "下中" }, { id: "br", label: "右下" },
  { id: "tile", label: "平铺" },
];

const percentDone = computed(() => {
  const p = progress.value;
  return p && p.total > 0 ? Math.min(100, Math.round((p.done / p.total) * 100)) : 0;
});

async function addFiles() {
  const picked = await openFileDialog({ multiple: true, filters: IMAGE_FILTERS });
  if (Array.isArray(picked)) {
    for (const f of picked) if (!files.value.includes(f)) files.value.push(f);
  }
}

async function pickOutDir() {
  const d = await openFileDialog({ directory: true });
  if (typeof d === "string") outDir.value = d;
}

async function run() {
  if (!files.value.length) {
    toast.show("请先添加要处理的图片", "error");
    return;
  }
  if (!outDir.value.trim()) {
    toast.show("请选择输出目录", "error");
    return;
  }
  const cfg = {
    files: files.value,
    outDir: outDir.value,
    format: format.value === "keep" ? null : format.value,
    quality: quality.value,
    resize: resizeOn.value
      ? {
          mode: resizeMode.value,
          w: resizeW.value,
          h: resizeH.value,
          keepAspect: keepAspect.value,
          percent: percent.value,
        }
      : null,
    rename: renameOn.value
      ? {
          prefix: renamePrefix.value,
          useDate: renameDate.value,
          start: renameStart.value,
          pad: renamePad.value,
        }
      : null,
    watermark: wmOn.value
      ? {
          text: wmText.value,
          image: null,
          position: wmPosition.value,
          opacity: wmOpacity.value,
          color: wmColor.value,
          fontSize: Math.round(wmFontRatio.value * 900),
          margin: 0.04,
          imageScale: 0.2,
        }
      : null,
    adjustments: null,
  };

  ui.busy = true;
  progress.value = { done: 0, total: files.value.length, current: "", success: true, message: "开始处理", finished: false };
  resultText.value = "";
  try {
    const r = await invoke<{ success: number; failed: number; cancelled: boolean }>("run_batch", { cfg });
    resultText.value = r.cancelled
      ? `已取消 · 成功 ${r.success} 张`
      : `完成 · 成功 ${r.success} 张，失败 ${r.failed} 张`;
    toast.show(resultText.value, r.failed > 0 ? "error" : "success");
  } catch (e) {
    toast.show(`批量处理失败：${e}`, "error");
  } finally {
    ui.busy = false;
  }
}

async function cancel() {
  await invoke("batch_cancel");
}

async function openOut() {
  if (!outDir.value) return;
  try {
    await openPath(outDir.value);
  } catch (e) {
    toast.show(`打开目录失败：${e}`, "error");
  }
}

function displayName(p: string) {
  return p.split(/[\\/]/).pop() || p;
}
</script>

<template>
  <GlassDialog
    title="批量处理"
    subtitle="格式转换 · 尺寸调整 · 批量重命名 · 批量加水印，Rayon 多核并行执行"
    width="640px"
    :closable="!ui.busy"
    @close="ui.closeDialog()"
  >
    <div class="space-y-4">
      <!-- 文件列表 -->
      <div>
        <div class="mb-1.5 flex items-center justify-between">
          <label class="qy-label !mb-0">图片列表（{{ files.length }} 张）</label>
          <div class="flex gap-1.5">
            <button class="qy-chip !py-1" @click="addFiles"><AppIcon name="plus" :size="12" /> 添加</button>
            <button class="qy-chip !py-1" @click="files = []">清空</button>
          </div>
        </div>
        <div class="qy-card max-h-24 overflow-y-auto text-[11px] leading-relaxed text-neutral-400">
          <div v-if="!files.length" class="text-neutral-600">当前目录没有图片，请点击「添加」选择文件</div>
          <div v-for="f in files" :key="f" class="truncate" :title="f">{{ displayName(f) }}</div>
        </div>
        <p class="mt-1 text-[10px] text-neutral-600">默认载入当前文件夹内的全部图片</p>
      </div>

      <!-- 输出目录 -->
      <div>
        <label class="qy-label">输出目录</label>
        <div class="flex gap-2">
          <input v-model="outDir" class="qy-input flex-1" placeholder="输出目录" />
          <button class="qy-btn qy-btn-ghost shrink-0 !px-3" @click="pickOutDir">选择…</button>
        </div>
      </div>

      <!-- 格式转换 -->
      <div class="qy-card">
        <h3 class="qy-section-title">格式转换</h3>
        <div class="flex flex-wrap items-center gap-1.5">
          <button
            v-for="f in [{ id: 'keep', label: '保持原格式' }, { id: 'jpg', label: 'JPG' }, { id: 'png', label: 'PNG' }, { id: 'webp', label: 'WebP' }]"
            :key="f.id"
            class="qy-chip"
            :class="{ 'qy-chip-on': format === f.id }"
            @click="format = f.id"
          >{{ f.label }}</button>
        </div>
        <div v-if="format === 'jpg' || format === 'webp'" class="mt-3">
          <div class="mb-1 flex justify-between text-[11px]">
            <span class="text-neutral-400">画质</span><span class="text-accent-light">{{ quality }}</span>
          </div>
          <input v-model.number="quality" class="qy-range" type="range" min="1" max="100" step="1" />
        </div>
      </div>

      <!-- 尺寸调整 -->
      <div class="qy-card">
        <div class="mb-2 flex items-center justify-between">
          <h3 class="qy-section-title !mb-0">尺寸调整</h3>
          <label class="qy-check"><input v-model="resizeOn" type="checkbox" class="accent-accent" /> 启用</label>
        </div>
        <div v-if="resizeOn" class="space-y-3">
          <div class="flex gap-1.5">
            <button class="qy-chip" :class="{ 'qy-chip-on': resizeMode === 'pixels' }" @click="resizeMode = 'pixels'">按像素</button>
            <button class="qy-chip" :class="{ 'qy-chip-on': resizeMode === 'percent' }" @click="resizeMode = 'percent'">按百分比</button>
          </div>
          <div v-if="resizeMode === 'pixels'" class="grid grid-cols-2 gap-3">
            <div><label class="qy-label">宽度 (px)</label><input v-model.number="resizeW" class="qy-input" type="number" min="1" /></div>
            <div><label class="qy-label">高度 (px)</label><input v-model.number="resizeH" class="qy-input" type="number" min="1" /></div>
          </div>
          <div v-else>
            <div class="mb-1 flex justify-between text-[11px]"><span class="text-neutral-400">缩放比例</span><span class="text-accent-light">{{ percent }}%</span></div>
            <input v-model.number="percent" class="qy-range" type="range" min="1" max="400" step="1" />
          </div>
          <label v-if="resizeMode === 'pixels'" class="qy-check">
            <input v-model="keepAspect" type="checkbox" class="accent-accent" /> 保持宽高比（在指定框内等比适配）
          </label>
        </div>
      </div>

      <!-- 批量重命名 -->
      <div class="qy-card">
        <div class="mb-2 flex items-center justify-between">
          <h3 class="qy-section-title !mb-0">批量重命名</h3>
          <label class="qy-check"><input v-model="renameOn" type="checkbox" class="accent-accent" /> 启用</label>
        </div>
        <div v-if="renameOn" class="grid grid-cols-2 gap-3">
          <div><label class="qy-label">前缀</label><input v-model="renamePrefix" class="qy-input" /></div>
          <div class="flex items-end pb-2">
            <label class="qy-check"><input v-model="renameDate" type="checkbox" class="accent-accent" /> 附加日期</label>
          </div>
          <div><label class="qy-label">起始序号</label><input v-model.number="renameStart" class="qy-input" type="number" min="0" /></div>
          <div><label class="qy-label">序号位数</label><input v-model.number="renamePad" class="qy-input" type="number" min="1" max="8" /></div>
        </div>
      </div>

      <!-- 批量水印 -->
      <div class="qy-card">
        <div class="mb-2 flex items-center justify-between">
          <h3 class="qy-section-title !mb-0">批量水印</h3>
          <label class="qy-check"><input v-model="wmOn" type="checkbox" class="accent-accent" /> 启用</label>
        </div>
        <div v-if="wmOn" class="space-y-3">
          <div class="flex gap-2">
            <input v-model="wmText" class="qy-input flex-1" placeholder="水印文字" />
            <input v-model="wmColor" type="color" class="qy-input h-9 w-14 shrink-0" />
          </div>
          <div class="flex flex-wrap gap-1.5">
            <button
              v-for="p in POSITIONS" :key="p.id"
              class="qy-chip !px-2 !py-1"
              :class="{ 'qy-chip-on': wmPosition === p.id }"
              @click="wmPosition = p.id"
            >{{ p.label }}</button>
          </div>
          <div class="grid grid-cols-2 gap-3">
            <div>
              <div class="mb-1 flex justify-between text-[11px]"><span class="text-neutral-400">透明度</span><span class="text-accent-light">{{ Math.round(wmOpacity * 100) }}%</span></div>
              <input v-model.number="wmOpacity" class="qy-range" type="range" min="0" max="1" step="0.05" />
            </div>
            <div>
              <div class="mb-1 flex justify-between text-[11px]"><span class="text-neutral-400">字号</span><span class="text-accent-light">{{ Math.round(wmFontRatio * 100) }}%</span></div>
              <input v-model.number="wmFontRatio" class="qy-range" type="range" min="0.02" max="0.1" step="0.005" />
            </div>
          </div>
        </div>
      </div>

      <!-- 进度 -->
      <div v-if="progress" class="qy-card">
        <div class="mb-2 flex items-center justify-between text-[11px]">
          <span class="text-neutral-300">{{ progress.message }}</span>
          <span class="tabular-nums text-accent-light">{{ progress.done }} / {{ progress.total }}</span>
        </div>
        <div class="h-1.5 overflow-hidden rounded-full bg-white/10">
          <div class="h-full rounded-full bg-accent shadow-glow transition-all duration-200" :style="{ width: `${percentDone}%` }" />
        </div>
        <div class="mt-1.5 truncate text-[10px] text-neutral-500">{{ progress.current }}</div>
      </div>
      <div v-if="resultText" class="text-center text-[11px] text-accent-light">{{ resultText }}</div>
    </div>

    <template #footer>
      <div class="flex items-center justify-between gap-3">
        <button class="qy-btn qy-btn-ghost" :disabled="ui.busy" @click="openOut">
          <AppIcon name="folderOpen" :size="14" /> 打开输出目录
        </button>
        <div class="flex gap-2">
          <button class="qy-btn qy-btn-ghost" :disabled="!ui.busy" @click="cancel">取消任务</button>
          <button class="qy-btn qy-btn-primary" :disabled="ui.busy || !files.length" @click="run">
            <AppIcon name="play" :size="14" /> {{ ui.busy ? "处理中…" : "开始处理" }}
          </button>
        </div>
      </div>
    </template>
  </GlassDialog>
</template>
