<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { useViewerStore } from "../stores/viewer";
import { useEditorStore } from "../stores/editor";
import { useUiStore } from "../stores/ui";
import { useToastStore } from "../stores/toast";
import { saveEdit } from "./save";
import AppIcon from "./AppIcon.vue";
import BrandMark from "./BrandMark.vue";

const store = useViewerStore();
const editor = useEditorStore();
const ui = useUiStore();
const toast = useToastStore();
const menuOpen = ref(false);
const menuEl = ref<HTMLElement | null>(null);
const menuScrollEl = ref<HTMLElement | null>(null);

// 每次展开回到顶部；小窗口滚动后重新打开不会停在半截
watch(menuOpen, (v) => {
  if (v && menuScrollEl.value) menuScrollEl.value.scrollTop = 0;
});

// Esc 优先关闭菜单，避免冒泡成「退出编辑 / 退出全屏」
function onMenuKey(e: KeyboardEvent) {
  if (e.key === "Escape" && menuOpen.value) {
    e.preventDefault();
    e.stopPropagation();
    menuOpen.value = false;
  }
}

const IMAGE_FILTERS = [
  {
    name: "图片文件",
    extensions: [
      "jpg", "jpeg", "jfif", "png", "gif", "bmp", "webp", "avif", "svg",
      "ico", "tif", "tiff", "heic", "heif", "psd",
    ],
  },
];

async function onOpenFile() {
  const selected = await openFileDialog({ multiple: false, filters: IMAGE_FILTERS });
  if (typeof selected === "string") {
    store.openPath(selected);
  }
}

async function onOpenFolder() {
  const selected = await openFileDialog({ directory: true });
  if (typeof selected === "string") {
    store.openFolder(selected);
  }
}

// 中间状态文字：文件名 · 分辨率 · 序号
const statusText = computed(() => {
  const cur = store.current;
  if (!cur) return "未打开影像";
  const parts = [cur.name];
  if (store.imgW) parts.push(`${store.imgW} × ${store.imgH}`);
  if (store.hasImages) parts.push(`${store.currentIndex + 1} / ${store.images.length}`);
  return parts.join("  ·  ");
});

// 点击菜单外部关闭
function onDocClick(e: MouseEvent) {
  if (menuOpen.value && menuEl.value && !menuEl.value.contains(e.target as Node)) {
    menuOpen.value = false;
  }
}
onMounted(() => {
  document.addEventListener("click", onDocClick, true);
  window.addEventListener("keydown", onMenuKey, true);
});
onBeforeUnmount(() => {
  document.removeEventListener("click", onDocClick, true);
  window.removeEventListener("keydown", onMenuKey, true);
});

// Ctrl+O 快捷键（由 App.vue 派发）
onMounted(() => window.addEventListener("qingying:open-file", onOpenFile));
onBeforeUnmount(() => window.removeEventListener("qingying:open-file", onOpenFile));

interface MenuItem {
  icon: string;
  label: string;
  key?: string;
  action: () => void;
  active?: boolean;
  disabled?: boolean;
  divider?: boolean; // 分组标题后的分隔
}

const THEME_LABEL: Record<string, string> = {
  dark: "深色主题",
  light: "浅色主题",
  auto: "跟随系统",
};

async function copyImage() {
  const p = store.current?.path;
  if (!p) return;
  try {
    await invoke("copy_image_to_clipboard", { path: p });
    toast.show("图片已复制到剪贴板");
  } catch (e) {
    toast.show(`复制失败：${e}`, "error");
  }
}

const menuGroups = computed<{ title: string; items: MenuItem[] }[]>(() => [
  {
    title: "文件",
    items: [
      { icon: "folder", label: "打开图片", key: "Ctrl+O", action: onOpenFile },
      { icon: "folderOpen", label: "打开文件夹", action: onOpenFolder },
      { icon: "copy", label: "复制图片到剪贴板", action: copyImage, disabled: !store.current?.path },
    ],
  },
  {
    title: "编辑",
    items: [
      {
        icon: "edit",
        label: editor.editing ? "退出编辑" : "编辑图片",
        key: "E",
        action: () => (editor.editing ? editor.cancelEdit() : editor.startEdit()),
        disabled: !store.current?.path,
        active: editor.editing,
      },
      {
        icon: "download",
        label: "保存编辑结果",
        key: "Ctrl+S",
        action: () => saveEdit(),
        disabled: !editor.isDirty,
      },
    ],
  },
  {
    title: "批量与工具",
    items: [
      { icon: "batch", label: "批量处理…", key: "Ctrl+B", action: () => ui.openDialog("batch") },
      { icon: "layers", label: "长图拼接…", action: () => ui.openDialog("stitch") },
      { icon: "pdf", label: "图片转 PDF…", action: () => ui.openDialog("pdfBuild") },
      { icon: "pdf", label: "PDF 拆图…", action: () => ui.openDialog("pdfExtract") },
    ],
  },
  {
    title: "浏览",
    items: [
      { icon: "chevron-left", label: "上一张", key: "←", action: () => store.prev(), disabled: !store.hasImages },
      { icon: "chevron-right", label: "下一张", key: "→", action: () => store.next(), disabled: !store.hasImages },
    ],
  },
  {
    title: "缩放",
    items: [
      { icon: "zoom-in", label: "放大", key: "+", action: () => store.zoomByFactor(1.2), disabled: !store.hasImages },
      { icon: "zoom-out", label: "缩小", key: "-", action: () => store.zoomByFactor(1 / 1.2), disabled: !store.hasImages },
      { icon: "fit", label: "适应窗口", key: "0", action: () => store.fitToViewport(), disabled: !store.hasImages },
      { icon: "one-to-one", label: "原始大小", key: "1", action: () => store.actualSize(), disabled: !store.hasImages },
    ],
  },
  {
    title: "视图",
    items: [
      { icon: "rotate-ccw", label: "向左旋转", key: "L", action: () => store.rotateBy(-90), disabled: !store.hasImages },
      { icon: "rotate-cw", label: "向右旋转", key: "R", action: () => store.rotateBy(90), disabled: !store.hasImages },
      { icon: "flip-h", label: "水平翻转", action: () => store.toggleFlipH(), active: store.transform.flipH, disabled: !store.hasImages },
      { icon: "flip-v", label: "垂直翻转", action: () => store.toggleFlipV(), active: store.transform.flipV, disabled: !store.hasImages },
      { icon: "film", label: "底部胶片栏", action: () => store.toggleFilmstrip(), active: store.filmstripVisible },
      { icon: "info", label: "信息面板", key: "I", action: () => store.toggleSidePanel(), active: store.sidePanelOpen },
      { icon: "fullscreen", label: "全屏沉浸", key: "F", action: () => emit("toggleFullscreen"), active: store.fullscreen },
    ],
  },
  {
    title: "外观",
    items: [
      {
        icon: store.theme === "dark" ? "moon" : store.theme === "light" ? "sun" : "sparkles",
        label: `主题：${THEME_LABEL[store.theme]}（点击切换）`,
        action: () => store.toggleTheme(),
      },
      { icon: "sliders", label: "设为跟随系统", action: () => store.setTheme("auto"), active: store.theme === "auto" },
      { icon: "info", label: "系统集成与缓存…", action: () => ui.openDialog("association") },
    ],
  },
]);

const emit = defineEmits<{ (e: "toggleFullscreen"): void }>();
</script>

<template>
  <header
    class="glass relative z-[60] flex h-14 shrink-0 items-center border-b border-black/[0.06] px-5 dark:border-white/[0.06]"
  >
    <!-- 左：品牌符号 + 中文品牌名（规范：顶部栏 = 主符号 + 清映） -->
    <div class="flex items-center gap-3">
      <BrandMark :size="26" :tone="store.resolvedTheme === 'light' ? 'ink' : 'brand'" />
      <span class="font-brand text-[17px] font-semibold tracking-[0.24em] text-neutral-900 dark:text-neutral-100 select-none"
        >清映</span
      >
      <div class="ml-1 h-px w-16 bg-gradient-to-r from-neutral-600/70 to-transparent" />
    </div>

    <!-- 中：状态文字 -->
    <div class="mx-6 flex min-w-0 flex-1 items-center justify-center">
      <span
        class="max-w-[520px] truncate text-xs tracking-wide text-neutral-600 dark:text-neutral-400"
        :title="store.current?.path || '尚未打开图片'"
        >{{ statusText }}</span
      >
    </div>

    <!-- 右：汉堡菜单 -->
    <div class="flex items-center gap-1" ref="menuEl">
      <button
        class="flex h-9 w-9 items-center justify-center rounded-lg text-neutral-400 transition-all duration-150 hover:bg-white/10 hover:text-accent-light"
        :class="{ 'bg-white/10 text-accent-light': menuOpen }"
        title="菜单"
        @click.stop="menuOpen = !menuOpen"
      >
        <svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
          <path d="M2.5 4.5h13M2.5 9h13M2.5 13.5h13" />
        </svg>
      </button>

      <!-- 下拉菜单：玻璃面板 -->
      <transition
        enter-active-class="transition duration-150 ease-out"
        enter-from-class="opacity-0 -translate-y-1 scale-95"
        leave-active-class="transition duration-100 ease-in"
        leave-to-class="opacity-0 -translate-y-1 scale-95"
      >
        <nav
          v-show="menuOpen"
          class="qy-menu glass absolute right-4 top-[52px] rounded-2xl border border-white/10 p-2 shadow-2xl shadow-black/50"
        >
          <div ref="menuScrollEl" class="qy-menu-scroll">
            <div class="qy-menu-grid">
              <section v-for="group in menuGroups" :key="group.title" class="qy-menu-group">
                <div class="qy-menu-title">{{ group.title }}</div>
                <button
                  v-for="item in group.items"
                  :key="item.label"
                  class="menu-item"
                  :class="{ 'menu-item-active': item.active, 'menu-item-disabled': item.disabled }"
                  :disabled="item.disabled"
                  @click="item.action(); (item.label !== '全屏沉浸') && (menuOpen = false)"
                >
                  <span class="flex min-w-0 items-center gap-2.5">
                    <AppIcon :name="item.icon" :size="15" />
                    <span class="truncate text-xs">{{ item.label }}</span>
                  </span>
                  <span v-if="item.key" class="menu-kbd">{{ item.key }}</span>
                  <span v-else-if="item.active" class="h-1.5 w-1.5 shrink-0 rounded-full bg-accent shadow-glow" />
                </button>
              </section>
            </div>
          </div>
        </nav>
      </transition>
    </div>
  </header>
</template>

<style scoped>
/* 菜单高度受视口约束，超出部分内部滚动，避免被根容器 overflow-hidden 裁掉。
 * 注意：高度上限必须加在「外层滚动容器」上，不能直接加在多列容器上——
 * column-count 在高度受限时会把放不下的分组排到右侧，被 overflow-x:hidden 裁掉，
 * 底部项就再也点不到了。这里让多列容器保持 auto 高度（浏览器自动均衡列），
 * 外层负责限高与纵向滚动。 */
.qy-menu {
  width: 264px;
  max-height: min(560px, calc(100vh - 72px));
  max-height: min(560px, calc(100dvh - 72px));
  display: flex;
  flex-direction: column;
}
.qy-menu-scroll {
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  overscroll-behavior: contain;
}
.qy-menu-grid {
  column-count: 1;
}
.qy-menu-group {
  break-inside: avoid;
}
/* 窗口够宽时改为双列，菜单整体高度减半 */
@media (min-width: 820px) {
  .qy-menu {
    width: 500px;
  }
  .qy-menu-grid {
    column-count: 2;
    column-gap: 10px;
  }
}
.qy-menu-title {
  @apply px-3 pb-1 pt-1.5 text-[10px] font-medium uppercase tracking-[0.18em] text-neutral-600;
}
.menu-item {
  @apply flex w-full items-center justify-between gap-2 rounded-lg px-3 py-1.5 text-neutral-300
    transition-colors duration-100;
}
.menu-item:not(.menu-item-disabled):hover {
  @apply bg-accent/20 text-white;
}
.menu-item-active {
  @apply text-accent-light;
}
.menu-item-disabled {
  @apply opacity-30;
}
.menu-kbd {
  @apply rounded bg-white/10 px-1.5 py-0.5 font-mono text-[10px] text-neutral-500;
}
html:not(.dark) .menu-item {
  @apply text-neutral-700;
}
html:not(.dark) .menu-item:not(.menu-item-disabled):hover {
  @apply bg-accent/10 text-neutral-900;
}
html:not(.dark) .qy-menu-title {
  @apply text-neutral-500;
}
html:not(.dark) .menu-kbd {
  @apply bg-black/5 text-neutral-500;
}
</style>



