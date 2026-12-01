<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useViewerStore } from "./stores/viewer";
import { useEditorStore } from "./stores/editor";
import { useUiStore } from "./stores/ui";
import { saveEdit } from "./components/save";
import TopBar from "./components/TopBar.vue";
import ImageCanvas from "./components/ImageCanvas.vue";
import Filmstrip from "./components/Filmstrip.vue";
import SidePanel from "./components/SidePanel.vue";
import EmptyState from "./components/EmptyState.vue";
import EditToolbar from "./components/EditToolbar.vue";
import EditPanel from "./components/EditPanel.vue";
import Toast from "./components/Toast.vue";
import ContextMenu from "./components/ContextMenu.vue";
import BatchDialog from "./components/BatchDialog.vue";
import ToolsDialog from "./components/ToolsDialog.vue";
import AssociationDialog from "./components/AssociationDialog.vue";

const store = useViewerStore();
const editor = useEditorStore();
const ui = useUiStore();
const appWindow = getCurrentWindow();

const hoverTop = ref(false);
const TOOL_DIALOGS = ["stitch", "pdfBuild", "pdfExtract"];
const onToggleFsEvent = () => { void toggleFullscreen(); };

async function toggleFullscreen() {
  const fs = !store.fullscreen;
  await appWindow.setFullscreen(fs);
  store.setFullscreen(fs);
}

// 进入编辑模式自动展开右侧参数面板
watch(
  () => editor.editing,
  (v) => {
    if (v) store.sidePanelOpen = true;
  }
);

// ---------- 全局键盘快捷键 ----------
/** 输入控件（文本框 / 滑块 / 颜色选择器等）聚焦时不劫持按键 */
function isEditableTarget(t: EventTarget | null): boolean {
  const el = t as HTMLElement | null;
  if (!el || !el.tagName) return false;
  return (
    el.tagName === "INPUT" ||
    el.tagName === "TEXTAREA" ||
    el.tagName === "SELECT" ||
    el.isContentEditable
  );
}

function onKeyDown(e: KeyboardEvent) {
  if (ui.dialog && e.key !== "Escape") return; // 对话框打开时让位

  // 正在输入 / 拖动滑块时：只保留 Ctrl+S 保存与 Esc 失焦，其余快捷键全部让位
  if (isEditableTarget(e.target)) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      (e.target as HTMLElement).blur();
      saveEdit();
    } else if (e.key === "Escape") {
      (e.target as HTMLElement).blur();
    }
    return;
  }

  if (e.ctrlKey || e.metaKey) {
    const k = e.key.toLowerCase();
    if (k === "o") {
      e.preventDefault();
      window.dispatchEvent(new CustomEvent("qingying:open-file"));
    } else if (k === "s") {
      e.preventDefault();
      saveEdit();
    } else if (k === "b") {
      e.preventDefault();
      ui.openDialog("batch");
    }
    return;
  }

  switch (e.key) {
    case "ArrowLeft":
      store.prev();
      break;
    case "ArrowRight":
      store.next();
      break;
    case "+":
    case "=":
      store.zoomByFactor(1.2);
      break;
    case "-":
    case "_":
      store.zoomByFactor(1 / 1.2);
      break;
    case "0":
      store.fitToViewport();
      break;
    case "1":
      store.actualSize();
      break;
    case "r":
    case "R":
      if (!editor.editing) store.rotateBy(90);
      break;
    case "l":
    case "L":
      if (!editor.editing) store.rotateBy(-90);
      break;
    case "e":
    case "E":
      if (editor.editing) editor.cancelEdit();
      else editor.startEdit();
      break;
    case "f":
    case "F":
      toggleFullscreen();
      break;
    case "i":
    case "I":
      store.toggleSidePanel();
      break;
    case "Delete":
      if (!editor.editing) store.removeCurrent();
      break;
    case "Escape":
      if (ui.contextMenu) ui.hideMenu();
      else if (editor.editing) editor.cancelEdit();
      else if (store.fullscreen) toggleFullscreen();
      break;
  }
}

// ---------- 剪贴板粘贴打开 ----------
function onPaste(e: ClipboardEvent) {
  const items = e.clipboardData?.items;
  if (!items) return;
  for (const item of items) {
    if (item.type.startsWith("image/")) {
      const file = item.getAsFile();
      if (file) {
        const url = URL.createObjectURL(file);
        store.setClipboardImage(url, file.name || "剪贴板图片.png");
        return;
      }
    }
  }
}

function onMouseMove(e: MouseEvent) {
  if (!store.fullscreen) {
    hoverTop.value = false;
    return;
  }
  hoverTop.value = e.clientY < 48;
}

const unlisteners: Array<() => void> = [];

onMounted(async () => {
  store.initTheme();

  window.addEventListener("keydown", onKeyDown);
  window.addEventListener("paste", onPaste);
  window.addEventListener("mousemove", onMouseMove);
  window.addEventListener("qingying:toggle-fullscreen", onToggleFsEvent);

  // 命令行参数 / 文件关联打开
  try {
    const r = await invoke<{ path: string | null }>("get_startup_path");
    if (r?.path) store.openPath(r.path);
  } catch {
    /* 忽略 */
  }

  // Tauri 拖放：拖入图片/文件夹直接打开
  unlisteners.push(
    await listen("tauri://drag-enter", () => (store.dragHover = true)),
    await listen("tauri://drag-leave", () => (store.dragHover = false)),
    await listen("tauri://drag-drop", (event: unknown) => {
      store.dragHover = false;
      const payload = event as { payload?: { type?: string; paths?: string[] } };
      const p = payload.payload;
      if (p?.type === "drop" && p.paths && p.paths.length > 0) {
        store.openPath(p.paths[0]);
      }
    })
  );
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeyDown);
  window.removeEventListener("paste", onPaste);
  window.removeEventListener("mousemove", onMouseMove);
  window.removeEventListener("qingying:toggle-fullscreen", onToggleFsEvent);
  unlisteners.forEach((fn) => fn());
});
</script>

<template>
  <div class="flex h-full flex-col overflow-hidden">
    <!-- 顶部工具栏（全屏沉浸时自动隐藏） -->
    <TopBar v-show="!store.fullscreen || hoverTop" @toggle-fullscreen="toggleFullscreen" />

    <div class="relative flex flex-1 overflow-hidden">
      <!-- 中央画布 / 空状态 -->
      <ImageCanvas v-if="store.hasImages" @toggle-fullscreen="toggleFullscreen" />
      <EmptyState v-else />

      <!-- 编辑模式顶部工具条 -->
      <EditToolbar v-if="editor.editing" />

      <!-- 右侧面板：编辑参数 / 图片信息（覆盖式滑出）
           面板固定在 z-50，明确高于画布内的裁剪层 / 标注层（z-20）与编辑工具条（z-30），
           否则裁剪 / 标注的全屏交互层会盖住面板并吃掉包括 X 在内的所有点击 -->
      <EditPanel
        v-if="editor.editing && store.sidePanelOpen"
        class="absolute inset-y-0 right-0 z-50 shadow-2xl"
      />
      <!-- 编辑会话中关闭参数面板后不再顶出「图片信息」面板，画布获得全部宽度 -->
      <SidePanel v-else-if="!editor.editing" class="absolute inset-y-0 right-0 z-50 shadow-2xl" />
    </div>

    <!-- 底部缩略图胶片栏 -->
    <Filmstrip />

    <!-- 全局浮层 -->
    <ContextMenu />
    <Toast />

    <BatchDialog v-if="ui.dialog === 'batch'" />
    <ToolsDialog v-else-if="ui.dialog && TOOL_DIALOGS.includes(ui.dialog)" />
    <AssociationDialog v-else-if="ui.dialog === 'association'" />
  </div>
</template>
