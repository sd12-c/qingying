<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { useViewerStore } from "../stores/viewer";
import { useEditorStore } from "../stores/editor";
import { useUiStore } from "../stores/ui";
import AppIcon from "./AppIcon.vue";
import CropOverlay from "./CropOverlay.vue";
import AnnotateLayer from "./AnnotateLayer.vue";

const store = useViewerStore();
const editor = useEditorStore();
const ui = useUiStore();
const container = ref<HTMLElement | null>(null);
const imgEl = ref<HTMLImageElement | null>(null);

const emit = defineEmits<{ (e: "toggleFullscreen"): void }>();

// ---------- 视口尺寸上报 ----------
let observer: ResizeObserver | null = null;
onMounted(() => {
  if (container.value) {
    observer = new ResizeObserver((entries) => {
      const rect = entries[0].contentRect;
      const wasFit = store.transform.x === 0 && store.transform.y === 0;
      store.onViewportResize(rect.width, rect.height);
      if (wasFit && store.hasImages) store.fitToViewport();
    });
    observer.observe(container.value);
  }
});
onBeforeUnmount(() => observer?.disconnect());

// ---------- 图片 URL：原图 / 超大图降采样预览缓存 ----------
interface PreviewInfo { path: string; width: number; height: number }
const displayUrl = ref<string | null>(null);
const previewActive = ref(false);
let lastPath = "";

function withReload(url: string): string {
  return store.reloadKey > 0 ? `${url}?r=${store.reloadKey}` : url;
}

async function refreshImage() {
  const p = store.current?.path || "";
  if (p && p !== lastPath && editor.editing) editor.cancelEdit();
  lastPath = p;
  if (!p) {
    displayUrl.value = store.clipboardUrl;
    previewActive.value = false;
    return;
  }
  // 先用原图即时显示，再异步尝试预览缓存
  displayUrl.value = store.currentUrl;
  previewActive.value = false;
  try {
    const info = await invoke<PreviewInfo>("get_preview", {
      path: p,
      size: Math.round(Math.max(store.viewportW || window.innerWidth, store.viewportH || window.innerHeight) * 1.5),
    });
    if ((store.current?.path || "") !== p) return; // 竞态：已切换到别的图
    previewActive.value = info.path !== p;
    displayUrl.value = info.path === p
      ? withReload(convertFileSrc(p))
      : `${convertFileSrc(info.path)}?r=${store.reloadKey}`;
    store.onImageLoaded(info.width, info.height);
  } catch {
    previewActive.value = false;
    displayUrl.value = store.currentUrl;
  }
}

watch(
  () => [store.current?.path, store.reloadKey, store.clipboardUrl],
  refreshImage,
  { immediate: true }
);

// ---------- 图片加载 ----------
function onLoad() {
  const el = imgEl.value;
  if (!el || previewActive.value) return;
  store.onImageLoaded(el.naturalWidth, el.naturalHeight);
}

// ---------- 滚轮缩放（以光标为中心） ----------
function onWheel(e: WheelEvent) {
  if (!displayUrl.value) return;
  e.preventDefault();
  const rect = container.value!.getBoundingClientRect();
  const cx = e.clientX - rect.left - rect.width / 2;
  const cy = e.clientY - rect.top - rect.height / 2;
  const factor = Math.exp(-e.deltaY * 0.0016);
  const clamped = Math.min(Math.max(factor, 0.6), 1.6);
  store.zoomAt(clamped, cx, cy);
}

// ---------- 拖拽平移 ----------
const dragging = ref(false);
let dragStart = { px: 0, py: 0, tx: 0, ty: 0 };

function onPointerDown(e: PointerEvent) {
  if (e.button !== 0 || !displayUrl.value) return;
  if (editor.editing && (editor.mode === "crop" || editor.mode === "annotate")) return;
  dragging.value = true;
  dragStart = {
    px: e.clientX,
    py: e.clientY,
    tx: store.transform.x,
    ty: store.transform.y,
  };
  (e.target as HTMLElement).setPointerCapture?.(e.pointerId);
}
function onPointerMove(e: PointerEvent) {
  if (!dragging.value) return;
  store.transform.x = dragStart.tx + (e.clientX - dragStart.px);
  store.transform.y = dragStart.ty + (e.clientY - dragStart.py);
}
function onPointerUp() {
  dragging.value = false;
}

// ---------- 双击：适应窗口 / 100% 切换 ----------
function onDblClick() {
  if (!displayUrl.value || editor.editing) return;
  const t = store.transform;
  const isFit = t.x === 0 && t.y === 0 && Math.abs(t.scale - 1) > 0.001;
  if (isFit) store.actualSize();
  else store.fitToViewport();
}

// ---------- 右键菜单 ----------
function onContextMenu(e: MouseEvent) {
  e.preventDefault();
  e.stopPropagation();
  ui.showMenu(e.clientX, e.clientY);
}

// ---------- 变换样式 ----------
const wrapperStyle = computed(() => {
  const t = store.transform;
  return {
    transform: `translate(calc(-50% + ${t.x}px), calc(-50% + ${t.y}px)) scale(${t.scale}) rotate(${t.rotate}deg) scaleX(${t.flipH ? -1 : 1}) scaleY(${t.flipV ? -1 : 1})`,
  };
});

const imgStyle = computed(() => {
  const s: Record<string, string> = {
    filter: editor.editing && editor.cssFilter ? editor.cssFilter : "none",
  };
  // 预览图是降采样副本：把它拉伸到原图像素尺寸，
  // 保证缩放基准与坐标换算（显示宽 / 原图宽）始终一致
  if (previewActive.value && store.imgW && store.imgH) {
    s.width = `${store.imgW}px`;
    s.height = `${store.imgH}px`;
  }
  return s;
});

/** 水印实时预览（与 Rust 导出的相对参数一致） */
const wmPreview = computed(() => {
  const wm = editor.watermark;
  if (!editor.editing || !wm.enabled || (!wm.text.trim() && !wm.image)) return null;
  const horiz = wm.position.includes("t") ? "flex-start" : wm.position.includes("b") ? "flex-end" : "center";
  const vert = wm.position.includes("l") ? "flex-start" : wm.position.includes("r") ? "flex-end" : "center";
  const align = wm.position === "mc" || wm.position === "tc" || wm.position === "bc" ? "center" : "flex-start";
  return {
    container: {
      display: "flex",
      flexDirection: "column" as const,
      justifyContent: horiz,
      alignItems: vert === "center" ? "center" : vert,
      padding: `${wm.margin * 100}%`,
      opacity: wm.opacity,
    },
    text: {
      color: wm.color,
      fontSize: `${Math.max(10, wm.fontRatio * store.imgH)}px`,
      fontFamily: "Microsoft YaHei, sans-serif",
      whiteSpace: "pre" as const,
      textAlign: align === "center" ? ("center" as const) : ("left" as const),
      textShadow: "0 1px 3px rgba(0,0,0,.5)",
    },
  };
});
</script>

<template>
  <div
    ref="container"
    class="checkerboard relative flex-1 select-none overflow-hidden"
    :class="dragging ? 'cursor-grabbing' : 'cursor-grab'"
    @wheel="onWheel"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerUp"
    @dblclick="onDblClick"
    @contextmenu="onContextMenu"
  >
    <div v-if="displayUrl" class="absolute left-1/2 top-1/2" :style="wrapperStyle">
      <img
        ref="imgEl"
        :src="displayUrl"
        :key="displayUrl"
        class="block max-w-none"
        draggable="false"
        decoding="async"
        :style="imgStyle"
        @load="onLoad"
      />
      <!-- 色温 / 色调近似预览叠加 -->
      <div
        v-if="editor.editing && editor.tempTintStyle"
        class="pointer-events-none absolute inset-0"
        :style="editor.tempTintStyle"
      />
      <!-- 水印预览 -->
      <div
        v-if="wmPreview"
        class="pointer-events-none absolute inset-0 overflow-hidden"
        :style="wmPreview.container"
      >
        <img
          v-if="editor.watermark.image"
          :src="convertFileSrc(editor.watermark.image)"
          class="max-w-none object-contain"
          :style="{ width: `${editor.watermark.imageScale * 100}%` }"
        />
        <span v-else :style="wmPreview.text">{{ editor.watermark.text }}</span>
      </div>
    </div>

    <!-- 编辑交互层 -->
    <CropOverlay
      v-if="editor.editing && editor.mode === 'crop'"
      :img-el="imgEl"
      :container-el="container"
    />
    <AnnotateLayer
      v-if="editor.editing"
      :img-el="imgEl"
      :container-el="container"
    />

    <!-- 悬浮胶囊工具条（编辑模式隐藏，避免与编辑交互冲突） -->
    <div
      v-if="store.hasImages && !editor.editing"
      class="absolute bottom-5 left-1/2 z-20 -translate-x-1/2 opacity-60 transition-all duration-200 hover:opacity-100"
      @pointerdown.stop
    >
      <div class="glass flex items-center gap-0.5 rounded-full border border-white/10 px-2 py-1.5 shadow-2xl shadow-black/40">
        <button class="fab" title="上一张 (←)" @click="store.prev()"><AppIcon name="chevron-left" :size="16" /></button>
        <button class="fab" title="下一张 (→)" @click="store.next()"><AppIcon name="chevron-right" :size="16" /></button>
        <span class="mx-1 h-4 w-px bg-white/10" />
        <button class="fab" title="缩小 (-)" @click="store.zoomByFactor(1 / 1.2)"><AppIcon name="zoom-out" :size="16" /></button>
        <button class="fab min-w-[54px] text-[11px] tabular-nums" :title="`当前缩放 ${store.scalePercent}`" @click="store.fitToViewport()">
          {{ store.scalePercent }}
        </button>
        <button class="fab" title="放大 (+)" @click="store.zoomByFactor(1.2)"><AppIcon name="zoom-in" :size="16" /></button>
        <span class="mx-1 h-4 w-px bg-white/10" />
        <button class="fab" title="适应窗口 (0)" @click="store.fitToViewport()"><AppIcon name="fit" :size="16" /></button>
        <button class="fab" title="原始大小 (1)" @click="store.actualSize()"><AppIcon name="one-to-one" :size="16" /></button>
        <span class="mx-1 h-4 w-px bg-white/10" />
        <button class="fab" title="向左旋转 (L)" @click="store.rotateBy(-90)"><AppIcon name="rotate-ccw" :size="16" /></button>
        <button class="fab" title="向右旋转 (R)" @click="store.rotateBy(90)"><AppIcon name="rotate-cw" :size="16" /></button>
        <button class="fab" :class="{ 'fab-on': store.transform.flipH }" title="水平翻转" @click="store.toggleFlipH()"><AppIcon name="flip-h" :size="16" /></button>
        <button class="fab" :class="{ 'fab-on': store.transform.flipV }" title="垂直翻转" @click="store.toggleFlipV()"><AppIcon name="flip-v" :size="16" /></button>
        <span class="mx-1 h-4 w-px bg-white/10" />
        <button class="fab" :class="{ 'fab-on': store.sidePanelOpen }" title="信息面板 (I)" @click="store.toggleSidePanel()"><AppIcon name="info" :size="16" /></button>
        <button class="fab" :class="{ 'fab-on': store.fullscreen }" :title="store.fullscreen ? '退出全屏 (F/Esc)' : '全屏 (F)'" @click="emit('toggleFullscreen')">
          <AppIcon :name="store.fullscreen ? 'fullscreen-exit' : 'fullscreen'" :size="16" />
        </button>
      </div>
    </div>

    <!-- 拖拽进入的辉光遮罩提示 -->
    <div
      class="pointer-events-none absolute inset-0 z-30 hidden items-center justify-center bg-accent-deep/10 backdrop-blur-sm"
      :class="{ '!flex': store.dragHover }"
    >
      <div class="rounded-2xl border-2 border-dashed border-accent/70 bg-base-deep/80 px-12 py-8 text-center shadow-glow">
        <div class="text-2xl font-medium tracking-wide text-white">释放以打开图片</div>
        <div class="mt-2 text-sm text-neutral-500">支持图片文件或文件夹</div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.fab {
  @apply flex h-8 w-8 items-center justify-center rounded-full text-neutral-400
    transition-all duration-150 hover:bg-accent/20 hover:text-accent-light;
}
.fab-on {
  @apply bg-accent/20 text-accent-light;
}
html:not(.dark) .fab {
  @apply text-neutral-500 hover:bg-accent/20 hover:text-accent-deep;
}
</style>
