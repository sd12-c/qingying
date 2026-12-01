<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useEditorStore, type Shape } from "../stores/editor";
import { useViewerStore } from "../stores/viewer";

const props = defineProps<{
  imgEl: HTMLImageElement | null;
  containerEl: HTMLElement | null;
}>();

const editor = useEditorStore();
const viewer = useViewerStore();
const tick = ref(0);
const draft = ref<Shape | null>(null);
const textInputEl = ref<HTMLInputElement | null>(null);

watch(
  () => editor.textInput,
  async (t) => {
    if (t) {
      await nextTick();
      textInputEl.value?.focus();
    }
  }
);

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

interface Geom { left: number; top: number; width: number; height: number; crLeft: number; crTop: number; }

function geom(): Geom | null {
  tick.value;
  const ir = props.imgEl?.getBoundingClientRect();
  const cr = props.containerEl?.getBoundingClientRect();
  if (!ir || !cr || !viewer.imgW || !viewer.imgH) return null;
  return {
    left: ir.left - cr.left, top: ir.top - cr.top,
    width: ir.width, height: ir.height, crLeft: cr.left, crTop: cr.top,
  };
}

function toImage(clientX: number, clientY: number): [number, number] | null {
  const g = geom();
  if (!g) return null;
  return [
    ((clientX - g.crLeft - g.left) / g.width) * viewer.imgW,
    ((clientY - g.crTop - g.top) / g.height) * viewer.imgH,
  ];
}

function sx(u: number): number {
  const g = geom();
  return g ? g.left + (u / viewer.imgW) * g.width : 0;
}
function sy(v: number): number {
  const g = geom();
  return g ? g.top + (v / viewer.imgH) * g.height : 0;
}

const strokeScale = computed(() => {
  const g = geom();
  return g ? g.width / viewer.imgW : 1;
});

const allShapes = computed<Shape[]>(() => {
  const arr = editor.shapes.slice();
  if (draft.value) arr.push(draft.value);
  return arr;
});

function linePoints(s: Shape): string {
  return s.points.map(([u, v]) => `${sx(u)},${sy(v)}`).join(" ");
}

function arrowHead(s: Shape): string[] {
  if (s.points.length < 2) return [];
  const [x0, y0] = [sx(s.points[0][0]), sy(s.points[0][1])];
  const [x1, y1] = [sx(s.points[1][0]), sy(s.points[1][1])];
  const ang = Math.atan2(y1 - y0, x1 - x0);
  const hl = Math.max(10, s.width * strokeScale.value * 4);
  return [150, -150].map((d) => {
    const a = ang + (d * Math.PI) / 180;
    return `${x1},${y1} ${x1 + hl * Math.cos(a)},${y1 + hl * Math.sin(a)}`;
  });
}

// ---------- 绘制交互 ----------
function onDown(e: PointerEvent) {
  if (editor.mode !== "annotate" || e.button !== 0) return;
  e.preventDefault();
  e.stopPropagation();
  const p = toImage(e.clientX, e.clientY);
  if (!p) return;
  if (editor.shapeTool === "text") {
    editor.textInput = { x: p[0], y: p[1], value: "" };
    return;
  }
  draft.value = {
    kind: editor.shapeTool,
    points: editor.shapeTool === "pen" ? [p] : [p, [...p]],
    color: editor.shapeColor,
    width: editor.shapeWidth,
  };
}

function onMove(e: PointerEvent) {
  if (!draft.value) return;
  const p = toImage(e.clientX, e.clientY);
  if (!p) return;
  if (draft.value.kind === "pen") {
    draft.value = { ...draft.value, points: [...draft.value.points, p] };
  } else {
    draft.value = { ...draft.value, points: [draft.value.points[0], p] };
  }
}

function onUp() {
  const d = draft.value;
  if (!d) return;
  if (d.kind !== "pen" && d.points.length >= 2) {
    const [a, b] = d.points;
    if (Math.abs(a[0] - b[0]) < 3 && Math.abs(a[1] - b[1]) < 3) {
      draft.value = null;
      return;
    }
  }
  editor.shapes.push(d);
  draft.value = null;
}

function commitText() {
  const t = editor.textInput;
  if (!t || !t.value.trim()) {
    editor.textInput = null;
    return;
  }
  editor.shapes.push({
    kind: "text",
    points: [[t.x, t.y]],
    color: editor.shapeColor,
    width: editor.shapeWidth,
    text: t.value,
    fontSize: Math.max(16, viewer.imgH * 0.03),
  });
  editor.textInput = null;
}
</script>

<template>
  <div
    class="absolute inset-0 z-20"
    :class="editor.mode === 'annotate' ? 'cursor-crosshair' : 'pointer-events-none'"
    @pointerdown="onDown"
  >
    <svg class="h-full w-full overflow-visible">
      <template v-for="(s, i) in allShapes" :key="i">
        <polyline
          v-if="s.kind === 'pen'"
          :points="linePoints(s)"
          :stroke="s.color"
          :stroke-width="s.width * strokeScale"
          fill="none"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
        <g v-else-if="s.kind === 'line' || s.kind === 'arrow'">
          <line
            v-if="s.points.length >= 2"
            :x1="sx(s.points[0][0])" :y1="sy(s.points[0][1])"
            :x2="sx(s.points[1][0])" :y2="sy(s.points[1][1])"
            :stroke="s.color" :stroke-width="s.width * strokeScale" stroke-linecap="round"
          />
          <polyline
            v-for="(pts, k) in s.kind === 'arrow' ? arrowHead(s) : []"
            :key="k"
            :points="pts"
            :stroke="s.color" :stroke-width="s.width * strokeScale"
            fill="none" stroke-linecap="round"
          />
        </g>
        <rect
          v-else-if="s.kind === 'rect' && s.points.length >= 2"
          :x="Math.min(sx(s.points[0][0]), sx(s.points[1][0]))"
          :y="Math.min(sy(s.points[0][1]), sy(s.points[1][1]))"
          :width="Math.abs(sx(s.points[1][0]) - sx(s.points[0][0]))"
          :height="Math.abs(sy(s.points[1][1]) - sy(s.points[0][1]))"
          :stroke="s.color" :stroke-width="s.width * strokeScale" fill="none"
        />
        <ellipse
          v-else-if="s.kind === 'ellipse' && s.points.length >= 2"
          :cx="(sx(s.points[0][0]) + sx(s.points[1][0])) / 2"
          :cy="(sy(s.points[0][1]) + sy(s.points[1][1])) / 2"
          :rx="Math.abs(sx(s.points[1][0]) - sx(s.points[0][0])) / 2"
          :ry="Math.abs(sy(s.points[1][1]) - sy(s.points[0][1])) / 2"
          :stroke="s.color" :stroke-width="s.width * strokeScale" fill="none"
        />
        <text
          v-else-if="s.kind === 'text'"
          :x="sx(s.points[0][0])"
          :y="sy(s.points[0][1]) + (s.fontSize || 24) * strokeScale"
          :fill="s.color"
          :font-size="(s.fontSize || 24) * strokeScale"
          font-family="Microsoft YaHei, sans-serif"
        >
          {{ s.text }}
        </text>
      </template>
    </svg>

    <!-- 文字输入浮层 -->
    <input
      v-if="editor.textInput"
      ref="textInputEl"
      v-model="editor.textInput.value"
      class="absolute z-30 rounded-lg border border-accent/70 bg-base-deep/95 px-2 py-1 text-xs text-white shadow-glow outline-none"
      :style="{ left: `${sx(editor.textInput.x)}px`, top: `${sy(editor.textInput.y)}px`, fontSize: `${Math.max(12, viewer.imgH * 0.03 * strokeScale)}px` }"
      placeholder="输入文字后回车"
      @pointerdown.stop
      @keydown.enter="commitText"
      @keydown.esc="editor.textInput = null"
      @blur="commitText"
    />
  </div>
</template>
