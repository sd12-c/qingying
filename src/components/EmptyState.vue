<script setup lang="ts">
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import { useViewerStore } from "../stores/viewer";
import AppIcon from "./AppIcon.vue";
import BrandMark from "./BrandMark.vue";

const store = useViewerStore();

const IMAGE_FILTERS = [
  {
    name: "图片文件",
    extensions: [
      "jpg", "jpeg", "jfif", "png", "gif", "bmp", "webp", "avif", "svg",
      "ico", "tif", "tiff", "heic", "heif", "psd",
    ],
  },
];

async function openFile() {
  const selected = await openFileDialog({ multiple: false, filters: IMAGE_FILTERS });
  if (typeof selected === "string") store.openPath(selected);
}
</script>

<template>
  <div class="relative flex flex-1 flex-col items-center justify-center gap-9 p-8 text-center">
    <!-- 启动页规范：主符号 + 中文品牌名 + 英文副标 -->
    <BrandMark :size="116" :tone="store.resolvedTheme === 'light' ? 'ink' : 'brand'" />

    <div class="flex flex-col items-center">
      <h1
        class="font-brand text-[46px] font-semibold leading-none tracking-[0.24em] text-neutral-900 select-none dark:text-neutral-100"
      >
        清映
      </h1>
      <p class="mt-4 font-brand text-[12px] uppercase tracking-[0.42em] text-neutral-500">
        Qingying Image Viewer
      </p>
      <p class="mt-6 text-[11px] tracking-[0.34em] text-neutral-600">轻量 · 专注 · 清晰</p>
    </div>

    <!-- 主按钮：深靛蓝底，hover 提亮为靛蓝光 -->
    <button
      class="group flex items-center gap-2.5 rounded-lg bg-accent px-8 py-3 text-sm font-medium text-white transition-colors duration-150 hover:bg-accent-light active:scale-[0.98]"
      @click="openFile"
    >
      <AppIcon
        name="image"
        :size="16"
        class="transition-transform duration-150 group-hover:scale-105"
      />
      打开图片
    </button>

    <!-- 底部提示行 -->
    <div class="absolute bottom-8 left-1/2 flex -translate-x-1/2 items-center gap-5 whitespace-nowrap">
      <span class="h-px w-20 bg-gradient-to-r from-transparent to-neutral-600/60" />
      <span class="text-xs tracking-[0.15em] text-neutral-600"
        >拖入图片 · 粘贴截图 · Ctrl+O</span
      >
      <span class="h-px w-20 bg-gradient-to-l from-transparent to-neutral-600/60" />
    </div>
  </div>
</template>


