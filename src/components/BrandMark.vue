<script setup lang="ts">
import { computed } from "vue";

/**
 * 清映主品牌符号：双矩形反射结构 + 中心光点。
 * - 外层圆角矩形 = 影像窗口 / 画布
 * - 倾斜叠放的反射片 = 清映 / 倒映
 * - 中心光点 = 焦点 / 清晰
 * 规范：不加复杂阴影与渐变发光，不拉伸变形；24px 下光点仍保持可见。
 */
const props = withDefaults(
  defineProps<{
    size?: number;
    /** brand: 深色底；reverse: 深靛蓝/银灰底反白；mono: 单色 currentColor */
    tone?: "brand" | "reverse" | "ink" | "mono";
  }>(),
  { size: 24, tone: "brand" }
);

let seq = 0;
const uid = `qy-mark-${++seq}`;

/** 小尺寸时光点与光晕适当放大，保证 24px 下仍能读出「焦点」 */
const small = computed(() => props.size <= 32);
const dotR = computed(() => (small.value ? 4.1 : 2.9));
const haloR = computed(() => (small.value ? 9.6 : 8));

const c = computed(() => {
  if (props.tone === "mono") {
    return {
      frame: "currentColor",
      from: "currentColor",
      to: "currentColor",
      edge: "currentColor",
      dot: "currentColor",
      sheetOpacity: 0.22,
      haloOpacity: 0,
    };
  }
  if (props.tone === "ink") {
    return {
      frame: "#1E3A8A",
      from: "#3B82F6",
      to: "#1E3A8A",
      edge: "#93C5FD",
      dot: "#FFFFFF",
      sheetOpacity: 0.9,
      haloOpacity: 0.35,
    };
  }
  if (props.tone === "reverse") {
    return {
      frame: "#FFFFFF",
      from: "#FFFFFF",
      to: "#BFDBFE",
      edge: "#FFFFFF",
      dot: "#FFFFFF",
      sheetOpacity: 0.35,
      haloOpacity: 0.4,
    };
  }
  return {
    frame: "#B8C2CC",
    from: "#60A5FA",
    to: "#1E3A8A",
    edge: "#93C5FD",
    dot: "#F5F9FF",
    sheetOpacity: 0.9,
    haloOpacity: 0.4,
  };
});
</script>

<template>
  <svg
    :width="props.size"
    :height="props.size"
    viewBox="0 0 64 64"
    fill="none"
    aria-hidden="true"
    class="shrink-0"
  >
    <defs>
      <linearGradient :id="`${uid}-sheet`" x1="28" y1="4" x2="60" y2="42" gradientUnits="userSpaceOnUse">
        <stop offset="0" :stop-color="c.from" :stop-opacity="c.sheetOpacity" />
        <stop offset="1" :stop-color="c.to" :stop-opacity="c.sheetOpacity" />
      </linearGradient>
      <radialGradient :id="`${uid}-halo`">
        <stop offset="0" stop-color="#FFFFFF" :stop-opacity="c.haloOpacity" />
        <stop offset="1" stop-color="#FFFFFF" stop-opacity="0" />
      </radialGradient>
    </defs>

    <!-- 取景框 -->
    <rect
      x="6.5"
      y="19.5"
      width="51"
      height="37"
      rx="7"
      :stroke="c.frame"
      stroke-width="4.2"
    />

    <!-- 反射片（后层，轻微错位倾斜） -->
    <g transform="rotate(-7 44 23)">
      <rect
        x="30"
        y="5.5"
        width="28.5"
        height="34"
        rx="4"
        :fill="`url(#${uid}-sheet)`"
        :stroke="c.edge"
        stroke-opacity="0.45"
        stroke-width="1.2"
      />
    </g>

    <!-- 中心光点 -->
    <circle cx="30.5" cy="37.5" :r="haloR" :fill="`url(#${uid}-halo)`" />
    <circle cx="30.5" cy="37.5" :r="dotR" :fill="c.dot" />
  </svg>
</template>

