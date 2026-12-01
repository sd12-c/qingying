<script setup lang="ts">
import { useEditorStore } from "../stores/editor";
import { useViewerStore } from "../stores/viewer";
import { saveEdit } from "./save";

const editor = useEditorStore();
const viewer = useViewerStore();

const modes = [
  { id: "adjust", label: "调色" },
  { id: "crop", label: "裁剪" },
  { id: "filter", label: "滤镜" },
  { id: "annotate", label: "标注" },
  { id: "watermark", label: "水印" },
] as const;

function setMode(id: typeof modes[number]["id"]) {
  editor.mode = id;
  if (id === "crop") editor.initCrop();
  if (id !== "annotate") editor.textInput = null;
}

function onSave() {
  saveEdit();
}
</script>

<template>
  <div
    class="pointer-events-none absolute left-0 top-0 z-30 flex justify-center px-4 pt-3"
    :style="{ right: viewer.sidePanelOpen ? '336px' : '0px' }"
  >
    <div
      class="glass pointer-events-auto flex max-w-full flex-wrap items-center justify-center gap-1 rounded-2xl border border-white/10 px-2 py-1.5 shadow-2xl shadow-black/40"
    >
      <span class="mx-2 text-[10px] uppercase tracking-[0.2em] text-accent-light/80">编辑</span>
      <button
        v-for="m in modes"
        :key="m.id"
        class="tab-btn"
        :class="{ 'tab-btn-on': editor.mode === m.id }"
        @click="setMode(m.id)"
      >
        {{ m.label }}
      </button>

      <span class="mx-1 h-4 w-px bg-white/10" />

      <button class="act-btn" title="撤销标注" :disabled="editor.shapes.length === 0" @click="editor.undoShape()">
        撤销
      </button>
      <button class="act-btn" title="重置当前调整" @click="editor.resetAdjust()">
        重置
      </button>
      <button
        class="act-btn"
        :class="{ 'act-btn-on': viewer.sidePanelOpen }"
        title="显示 / 隐藏参数面板 (I)"
        @click="viewer.toggleSidePanel()"
      >
        参数
      </button>
      <button class="act-btn" @click="editor.cancelEdit()">取消</button>
      <button
        class="ml-1 flex h-7 items-center rounded-full bg-accent/90 px-4 text-xs font-medium text-white shadow-glow transition-all hover:bg-accent-light disabled:opacity-40"
        :disabled="!editor.isDirty || editor.saving"
        @click="onSave"
      >
        {{ editor.saving ? "保存中…" : "保存" }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.tab-btn {
  @apply h-7 rounded-full px-3.5 text-xs text-neutral-400 transition-all duration-150
    hover:bg-white/10 hover:text-neutral-100;
}
.tab-btn-on {
  @apply bg-accent/25 text-accent-light;
}
.act-btn {
  @apply h-7 rounded-full px-3 text-xs text-neutral-500 transition-all duration-150
    hover:bg-white/10 hover:text-neutral-200 disabled:opacity-30;
}
.act-btn-on {
  @apply bg-accent/25 text-accent-light;
}
</style>

