<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useEditorStore, type CropRect } from "../stores/editor";
import { useViewerStore } from "../stores/viewer";

const props = defineProps<{
  imgEl: HTMLImageElement | null;
  containerEl: HTMLElement | null;
}>();

const editor = useEditorStore();
const viewer = useViewerStore();
const tick = ref(0);

let ro: ResizeObserver | null = null;
onMounted(() => {
  if (props.containerEl) {
    ro = new ResizeObserver(() => tick.value++);
    ro.observe(props.containerEl);
  }
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
});
onBeforeUnmount(() => {
  ro?.disconnect();
  window.removeEventListener("pointermove", onMove);
  window.removeEventListener("pointerup", onUp);
});

interface Geom {
  left: number;
  top: number;
  width: number;
  height: number;
  crLeft: number;
  crTop: number;
}

function geom(): Geom | null {
  tick.value; // 依赖：视口变化时重算
  const ir = props.imgEl?.getBoundingClientRect();
  const cr = props.containerEl?.getBoundingClientRect();
  if (!ir || !cr || !viewer.imgW || !viewer.imgH) return null;
  return {
    left: ir.left - cr.left,
    top: ir.top - cr.top,
    width: ir.width,
    height: ir.height,
    crLeft: cr.left,
    crTop: cr.top,
  };
}

function toImage(clientX: number, clientY: number): { u: number; v: number } | null {
  const g = geom();
  if (!g) return null;
  return {
    u: ((clientX - g.crLeft - g.left) / g.width) * viewer.imgW,
    v: ((clientY - g.crTop - g.top) / g.height) * viewer.imgH,
  };
}

const boxStyle = computed(() => {
  const g = geom();
  const c = editor.crop;
  if (!g || !c) return { display: "none" };
  const sx = g.width / viewer.imgW;
  const sy = g.height / viewer.imgH;
  return {
    left: `${g.left + c.x * sx}px`,
    top: `${g.top + c.y * sy}px`,
    width: `${c.w * sx}px`,
    height: `${c.h * sy}px`,
  };
});

interface Drag {
  mode: "move" | "resize" | "create";
  handle: string;
  startU: number;
  startV: number;
  orig: CropRect;
}
let drag: Drag | null = null;

const HANDLES = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];
const handleStyle: Record<string, string> = {
  nw: "left:-5px;top:-5px;cursor:nwse-resize",
  n: "left:50%;top:-5px;transform:translateX(-50%);cursor:ns-resize",
  ne: "right:-5px;top:-5px;cursor:nesw-resize",
  e: "right:-5px;top:50%;transform:translateY(-50%);cursor:ew-resize",
  se: "right:-5px;bottom:-5px;cursor:nwse-resize",
  s: "left:50%;bottom:-5px;transform:translateX(-50%);cursor:ns-resize",
  sw: "left:-5px;bottom:-5px;cursor:nesw-resize",
  w: "left:-5px;top:50%;transform:translateY(-50%);cursor:ew-resize",
};

function onDown(e: PointerEvent, handle = "") {
  if (e.button !== 0) return;
  e.preventDefault();
  e.stopPropagation();
  const p = toImage(e.clientX, e.clientY);
  if (!p) return;
  const orig: CropRect = editor.crop
    ? { ...editor.crop }
    : { x: p.u, y: p.v, w: 0, h: 0 };
  drag = {
    mode: handle ? "resize" : editor.crop ? "move" : "create",
    handle,
    startU: p.u,
    startV: p.v,
    orig,
  };
  if (!editor.crop) editor.crop = { x: p.u, y: p.v, w: 0, h: 0 };
}

function ratioValue(): number | null {
  const map: Record<string, number> = {
    "1:1": 1, "4:3": 4 / 3, "3:2": 3 / 2, "16:9": 16 / 9,
  };
  return map[editor.cropRatio] ?? null;
}

function clampRect(c: CropRect): CropRect {
  const min = Math.max(16, viewer.imgW * 0.01);
  let { x, y, w, h } = c;
  w = Math.max(min, w);
  h = Math.max(min, h);
  x = Math.min(Math.max(x, 0), Math.max(0, viewer.imgW - w));
  y = Math.min(Math.max(y, 0), Math.max(0, viewer.imgH - h));
  w = Math.min(w, viewer.imgW - x);
  h = Math.min(h, viewer.imgH - y);
  return { x, y, w, h };
}

function onMove(e: PointerEvent) {
  if (!drag) return;
  const p = toImage(e.clientX, e.clientY);
  if (!p) return;
  const du = p.u - drag.startU;
  const dv = p.v - drag.startV;
  const o = drag.orig;
  let next: CropRect;

  if (drag.mode === "move") {
    next = { x: o.x + du, y: o.y + dv, w: o.w, h: o.h };
  } else if (drag.mode === "create") {
    next = {
      x: Math.min(drag.startU, p.u),
      y: Math.min(drag.startV, p.v),
      w: Math.abs(du),
      h: Math.abs(dv),
    };
  } else {
    const hd = drag.handle;
    let x = o.x, y = o.y, w = o.w, h = o.h;
    if (hd.includes("w")) { x = o.x + du; w = o.w - du; }
    if (hd.includes("e")) { w = o.w + du; }
    if (hd.includes("n")) { y = o.y + dv; h = o.h - dv; }
    if (hd.includes("s")) { h = o.h + dv; }
    next = { x, y, w: Math.max(1, w), h: Math.max(1, h) };
  }

  const r = ratioValue();
  if (r && drag.mode !== "move") {
    // 以宽度为准调整高度，保持上/下锚点语义
    const h2 = next.w / r;
    if (drag.handle.includes("n")) next.y = next.y + next.h - h2;
    next.h = h2;
  }
  editor.crop = clampRect(next);
}

function onUp() {
  if (!drag) return;
  const c = editor.crop;
  if (c && (c.w < 16 || c.h < 16)) editor.crop = null;
  drag = null;
}

// 比例切换时同步裁剪框
watch(
  () => editor.cropRatio,
  () => {
    const r = ratioValue();
    const c = editor.crop;
    if (r && c) editor.crop = clampRect({ ...c, h: c.w / r });
  }
);
</script>

<template>
  <div class="absolute inset-0 z-20 overflow-hidden" @pointerdown.self="onDown($event)">
    <!-- 裁剪框 -->
    <div
      v-if="editor.crop"
      class="absolute border border-accent-light/90"
      :style="[boxStyle, { boxShadow: '0 0 0 9999px rgba(6,7,10,0.55)' }]"
      @pointerdown="onDown($event)"
    >
      <!-- 三分参考线 -->
      <div class="pointer-events-none absolute inset-0">
        <div class="absolute left-1/3 top-0 h-full w-px bg-white/25" />
        <div class="absolute left-2/3 top-0 h-full w-px bg-white/25" />
        <div class="absolute left-0 top-1/3 h-px w-full bg-white/25" />
        <div class="absolute left-0 top-2/3 h-px w-full bg-white/25" />
      </div>
      <div
        class="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 whitespace-nowrap rounded-full bg-black/60 px-2 py-0.5 text-[10px] text-white/90"
      >
        {{ Math.round(editor.crop.w) }} × {{ Math.round(editor.crop.h) }}
      </div>
      <!-- 8 手柄 -->
      <div
        v-for="h in HANDLES"
        :key="h"
        class="absolute h-2.5 w-2.5 rounded-full border border-white/80 bg-accent shadow-glow"
        :style="handleStyle[h]"
        @pointerdown.stop="onDown($event, h)"
      />
    </div>

    <div
      v-else
      class="pointer-events-none absolute bottom-24 left-1/2 -translate-x-1/2 rounded-full bg-black/60 px-4 py-2 text-[11px] text-white/80"
    >
      在图片上拖拽以绘制裁剪框
    </div>
  </div>
</template>
