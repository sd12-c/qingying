<script setup lang="ts">
// 20px 线性图标集（feather 风格，统一 stroke）
const props = withDefaults(
  defineProps<{ name: string; size?: number }>(),
  { size: 18 }
);

const paths: Record<string, string> = {
  // 文件夹打开
  folder: "M18.3 15.8a1.7 1.7 0 01-1.7 1.7H3.4a1.7 1.7 0 01-1.7-1.7V4.2a1.7 1.7 0 011.7-1.7h4.2L9.3 5h7.3a1.7 1.7 0 011.7 1.7v9.1z",
  // 左右切换
  "chevron-left": "M12.5 4.5L7 10l5.5 5.5",
  "chevron-right": "M7.5 4.5L13 10l-5.5 5.5",
  // 缩放
  "zoom-in": "M8.5 8.5v5M6 11h5M14.5 6.5l4 4M18.5 6.5l-4 4",
  "zoom-out": "M6 11h5M14.5 6.5l4 4M18.5 6.5l-4 4",
  fit: "M3 6V3h3M17 3h3v3M21 14v3h-3M7 17H3v-3M7 7h6v6H7z",
  "one-to-one": "M3 6v3h6V6M6 15v3M14 17h5M14 6h5",
  // 旋转
  "rotate-cw": "M17 4l2 2-2 2M19 6H9a5 5 0 000 10h4",
  "rotate-ccw": "M3 4L1 6l2 2M1 6h10a5 5 0 010 10H7",
  // 翻转
  "flip-h": "M10 2v16M4 6l4 4-4 4M16 6l-4 4 4 4",
  "flip-v": "M2 10h16M6 4l4 4 4-4M6 16l4-4 4 4",
  // 全屏
  fullscreen: "M3 7V3h4M13 3h4v4M17 13v4h-4M7 17H3v-4",
  "fullscreen-exit": "M7 3v4H3M17 3v4h4M17 17v4M7 21v-4H3",
  // 主题
  sun: "M10 5V2M10 18v-3M4.5 10H1.5M18.5 10h-3M5.8 5.8L3.7 3.7M16.3 16.3l-2.1-2.1M5.8 14.2l-2.1 2.1M16.3 3.7l-2.1 2.1M10 7a3 3 0 100 6 3 3 0 000-6z",
  moon: "M17 12.5A7 7 0 019.5 3 7.5 7.5 0 1017 12.5z",
  // 面板
  info: "M10 8.5v6M10 5.2v.1M2.5 10a7.5 7.5 0 1015 0 7.5 7.5 0 00-15 0z",
  panel: "M2.5 4.5h15a1 1 0 011 1v9a1 1 0 01-1 1h-15a1 1 0 01-1-1v-9a1 1 0 011-1zM13 4.5v11",
  // 胶片栏
  film: "M2.5 6.5h15v7h-15zM5.5 6.5v7M14.5 6.5v7M2.5 10h15",
  // 其他
  x: "M5 5l10 10M15 5L5 15",
  image: "M2.5 4.5h15v11h-15zM2.5 12l4-4 5 5 3-3 3 3M13 8.2v.1",
  clipboard: "M7 3.5h6v2H7zM6 5.5H4.5a1 1 0 00-1 1v10a1 1 0 001 1h11a1 1 0 001-1v-10a1 1 0 00-1-1H14M7 10h6M7 13.5h4",
  trash: "M5 6.5h10M8 6.5v-2h4v2M6 6.5l.6 10h6.8l.6-10M8.5 9.5v4M11.5 9.5v4",
  copy: "M7 2.5h7a1 1 0 011 1V4M4 4h9a1 1 0 011 1v12a1 1 0 01-1 1H4a1 1 0 01-1-1V5a1 1 0 011-1z",
  // 第二阶段：编辑 / 批量 / 工具
  edit: "M3 16.5l.8-3.6L12.6 4.1a1.5 1.5 0 012.1 0l1.2 1.2a1.5 1.5 0 010 2.1L7.1 16.2l-4.1.3zM11.5 5.2l3.3 3.3",
  crop: "M5 2.5v11a1 1 0 001 1h11M2.5 5h11a1 1 0 011 1v11",
  sliders: "M3 6h14M3 10h14M3 14h14M7 4v4M13 8v4M9 12v4",
  pen: "M3 17l3.5-.7L17 5.8a1.5 1.5 0 000-2.1l-.7-.7a1.5 1.5 0 00-2.1 0L3.7 13.5 3 17z",
  droplet: "M10 2.5c2.6 3.2 5 6 5 8.6a5 5 0 01-10 0c0-2.6 2.4-5.4 5-8.6z",
  layers: "M10 2.5l7.5 4-7.5 4-7.5-4 7.5-4zM2.5 10.5l7.5 4 7.5-4M2.5 14.5l7.5 4 7.5-4",
  batch: "M3 4.5h6v6H3zM11 4.5h6v6h-6zM3 12.5h6v4H3zM11 12.5h6v4h-6z",
  pdf: "M5 2.5h7l3 3v12H5zM12 2.5v3h3M7.5 11h5M7.5 14h5",
  sparkles: "M10 2.5l1.3 3.2 3.2 1.3-3.2 1.3L10 11.5 8.7 8.3 5.5 7l3.2-1.3L10 2.5zM16 13l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7.7-1.8z",
  link: "M8 12l4-4M7 6.5l1-1a3 3 0 014.2 0l1.3 1.3a3 3 0 010 4.2l-1 1M13 13.5l-1 1a3 3 0 01-4.2 0L6.5 13.2a3 3 0 010-4.2l1-1",
  settings: "M10 7a3 3 0 100 6 3 3 0 000-6zM10 2.5v1.2M10 16.3v1.2M2.5 10h1.2M16.3 10h1.2M4.7 4.7l.9.9M14.4 14.4l.9.9M15.3 4.7l-.9.9M5.6 14.4l-.9.9",
  check: "M4 10.5l4 4 8-8",
  plus: "M10 4v12M4 10h12",
  refresh: "M16.5 7A7 7 0 104 12M16.5 3.5V7H13",
  play: "M7 4.5l9 5.5-9 5.5z",
  stop: "M6 6h8v8H6z",
  folderOpen: "M2.2 8h15.6l-1.5 7.6a1.6 1.6 0 01-1.6 1.3H5.3a1.6 1.6 0 01-1.6-1.3L2.2 8zM3.6 8V5.2a1.6 1.6 0 011.6-1.6h3.6l1.5 1.8h5.2",
  download: "M10 3v9M6.5 8.5l3.5 3.5 3.5-3.5M4 16.5h12",
  arrowUp: "M10 16V4M6 8l4-4 4 4",
  arrowDown: "M10 4v12M6 12l4 4 4-4",
  type: "M4 5.5h12M10 5.5v11M7.5 16.5h5",
  square: "M4 4h12v12H4z",
  circle: "M10 3a7 7 0 100 14 7 7 0 000-14z",
  arrowRight: "M3 10h13M12 6l4 4-4 4",
};
</script>

<template>
  <svg
    :width="props.size"
    :height="props.size"
    viewBox="0 0 20 20"
    fill="none"
    stroke="currentColor"
    stroke-width="1.5"
    stroke-linecap="round"
    stroke-linejoin="round"
    class="shrink-0"
  >
    <path :d="paths[props.name] || ''" />
  </svg>
</template>

