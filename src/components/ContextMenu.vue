<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { useViewerStore } from "../stores/viewer";
import { useEditorStore } from "../stores/editor";
import { useUiStore } from "../stores/ui";
import { useToastStore } from "../stores/toast";
import AppIcon from "./AppIcon.vue";

const viewer = useViewerStore();
const editor = useEditorStore();
const ui = useUiStore();
const toast = useToastStore();

const IMAGE_FILTERS = [
  { name: "图片文件", extensions: ["jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff", "svg", "heic", "heif"] },
];

interface Item {
  icon: string;
  label: string;
  key?: string;
  action: () => void;
  disabled?: boolean;
  active?: boolean;
}
interface Group { title: string; items: Item[] }

async function copyImage() {
  const p = viewer.current?.path;
  if (!p) return;
  try {
    await invoke("copy_image_to_clipboard", { path: p });
    toast.show("图片已复制到剪贴板");
  } catch (e) {
    toast.show(`复制失败：${e}`, "error");
  }
}

async function copyPath() {
  const p = viewer.current?.path;
  if (!p) return;
  try {
    await navigator.clipboard.writeText(p);
    toast.show("路径已复制");
  } catch {
    toast.show("复制失败", "error");
  }
}

async function reveal() {
  const p = viewer.current?.path;
  if (!p) return;
  try {
    await invoke("reveal_in_explorer", { path: p });
  } catch (e) {
    toast.show(`打开失败：${e}`, "error");
  }
}

async function openImage() {
  const p = await openFileDialog({ multiple: false, filters: IMAGE_FILTERS });
  if (typeof p === "string") viewer.openPath(p);
}
async function openFolder() {
  const p = await openFileDialog({ directory: true });
  if (typeof p === "string") viewer.openFolder(p);
}

const groups = computed<Group[]>(() => [
  {
    title: "文件",
    items: [
      { icon: "folder", label: "打开图片", key: "Ctrl+O", action: openImage },
      { icon: "folderOpen", label: "打开文件夹", action: openFolder },
      { icon: "copy", label: "复制图片到剪贴板", action: copyImage, disabled: !viewer.current?.path },
      { icon: "link", label: "复制文件路径", action: copyPath, disabled: !viewer.current?.path },
      { icon: "layers", label: "在资源管理器中显示", action: reveal, disabled: !viewer.current?.path },
    ],
  },
  {
    title: "编辑与工具",
    items: [
      { icon: "edit", label: "编辑图片", key: "E", action: () => editor.startEdit(), disabled: !viewer.current?.path },
      { icon: "batch", label: "批量处理…", key: "Ctrl+B", action: () => ui.openDialog("batch") },
      { icon: "layers", label: "长图拼接…", action: () => ui.openDialog("stitch") },
      { icon: "pdf", label: "图片转 PDF…", action: () => ui.openDialog("pdfBuild") },
      { icon: "pdf", label: "PDF 拆图…", action: () => ui.openDialog("pdfExtract") },
    ],
  },
  {
    title: "视图",
    items: [
      { icon: "fit", label: "适应窗口", key: "0", action: () => viewer.fitToViewport(), disabled: !viewer.hasImages },
      { icon: "rotate-cw", label: "向右旋转", key: "R", action: () => viewer.rotateBy(90), disabled: !viewer.hasImages },
      { icon: "flip-h", label: "水平翻转", action: () => viewer.toggleFlipH(), disabled: !viewer.hasImages, active: viewer.transform.flipH },
      { icon: "fullscreen", label: "全屏沉浸", key: "F", action: () => window.dispatchEvent(new CustomEvent("qingying:toggle-fullscreen")), disabled: !viewer.hasImages },
    ],
  },
  {
    title: "系统",
    items: [
      { icon: "settings", label: "文件关联设置…", action: () => ui.openDialog("association") },
      {
        icon: viewer.theme === "dark" ? "moon" : viewer.theme === "light" ? "sun" : "sparkles",
        label: `主题：${{ dark: "深色", light: "浅色", auto: "跟随系统" }[viewer.theme]}`,
        action: () => viewer.toggleTheme(),
      },
    ],
  },
]);

/* ---------------- 定位与高度约束 ----------------
 * 菜单内容随分组增长，若直接按坐标摆放，窗口不够高时底部会被 html/body 的
 * overflow:hidden 裁掉且无法滚动。这里按「实测尺寸」摆放：
 *  - 下方放不下 → 向上翻转；
 *  - 右侧放不下 → 向左翻转；
 *  - 上下都放不下 → 限制 max-height 并在菜单内部滚动，保证每一项可达。
 */
const MARGIN = 8;
const menuEl = ref<HTMLElement | null>(null);
interface MenuPos {
  left: number;
  top: number;
  maxHeight: number;
  origin: string;
}
const pos = ref<MenuPos | null>(null);

function measure(m: { x: number; y: number }) {
  const el = menuEl.value;
  if (!el) return;
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const w = el.offsetWidth || 240;
  // pos 为空时尚未施加 max-height，scrollHeight 即内容自然高度
  const naturalH = el.scrollHeight;
  const maxHeight = Math.max(160, vh - MARGIN * 2);
  const h = Math.min(naturalH, maxHeight);
  let left = m.x;
  let top = m.y;
  if (left + w > vw - MARGIN) left = m.x - w;
  if (top + h > vh - MARGIN) top = m.y - h;
  left = Math.min(Math.max(MARGIN, left), Math.max(MARGIN, vw - w - MARGIN));
  top = Math.min(Math.max(MARGIN, top), Math.max(MARGIN, vh - h - MARGIN));
  pos.value = {
    left,
    top,
    maxHeight,
    origin: top < m.y ? "left bottom" : "left top",
  };
}

async function place(m: { x: number; y: number }) {
  pos.value = null; // 先解除高度限制，量取自然高度
  await nextTick();
  measure(m);
}

watch(
  () => ui.contextMenu,
  (m) => {
    // 关闭时保留上次位置，让离场过渡正常播放；再次打开会重新测量
    if (m) void place(m);
  },
  { flush: "post" }
);

function onResize() {
  const m = ui.contextMenu;
  if (m) void place(m);
}

const style = computed(() => {
  const p = pos.value;
  if (!p) return { visibility: "hidden" as const };
  return {
    left: `${p.left}px`,
    top: `${p.top}px`,
    maxHeight: `${p.maxHeight}px`,
    transformOrigin: p.origin,
  };
});

function onGlobalClick() {
  if (ui.contextMenu) ui.hideMenu();
}
function onKey(e: KeyboardEvent) {
  if (e.key === "Escape" && ui.contextMenu) {
    ui.hideMenu();
    e.stopPropagation();
  }
}
onMounted(() => {
  window.addEventListener("click", onGlobalClick);
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("resize", onResize);
});
onBeforeUnmount(() => {
  window.removeEventListener("click", onGlobalClick);
  window.removeEventListener("keydown", onKey, true);
  window.removeEventListener("resize", onResize);
});
</script>

<template>
  <transition
    enter-active-class="transition duration-100 ease-out"
    enter-from-class="opacity-0 scale-95"
    leave-active-class="transition duration-75 ease-in"
    leave-to-class="opacity-0 scale-95"
  >
    <nav
      v-if="ui.contextMenu"
      ref="menuEl"
      class="glass fixed z-[110] w-60 overflow-y-auto overflow-x-hidden overscroll-contain rounded-xl border border-white/10 p-1.5 shadow-2xl shadow-black/60"
      :style="style"
      @click.stop
      @contextmenu.prevent.stop
    >
      <div v-for="g in groups" :key="g.title" class="mb-1 last:mb-0">
        <div class="px-2.5 pb-1 pt-1.5 text-[9px] uppercase tracking-[0.18em] text-neutral-500 dark:text-neutral-600">
          {{ g.title }}
        </div>
        <button
          v-for="it in g.items"
          :key="it.label"
          class="group flex w-full items-center justify-between rounded-lg px-2.5 py-1.5 text-left text-[11px] text-neutral-600 transition-colors dark:text-neutral-300 hover:bg-accent/20 hover:text-white disabled:opacity-30"
          :disabled="it.disabled"
          @click="it.action(); ui.hideMenu()"
        >
          <span class="flex items-center gap-2.5">
            <AppIcon :name="it.icon" :size="14" />
            <span>{{ it.label }}</span>
          </span>
          <span v-if="it.key" class="font-mono text-[9px] text-neutral-500 dark:text-neutral-600">{{ it.key }}</span>
          <span v-else-if="it.active" class="h-1.5 w-1.5 rounded-full bg-accent shadow-glow" />
        </button>
      </div>
    </nav>
  </transition>
</template>

