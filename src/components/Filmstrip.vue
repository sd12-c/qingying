<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { useViewerStore, type ImageItem } from "../stores/viewer";

const store = useViewerStore();
const strip = ref<HTMLElement | null>(null);

/** 磁盘缩略图缓存：path → 缓存文件 URL（失效键含 mtime，文件改动会自动重建） */
const srcMap = ref<Record<string, string>>({});

watch(
  () => store.images,
  async (imgs) => {
    const targets = imgs.filter((i) => i.type === "file" && !srcMap.value[i.path]);
    // 每批 8 个并发，避免大文件夹一次性发起过多 IPC
    for (let i = 0; i < targets.length; i += 8) {
      const batch = targets.slice(i, i + 8);
      await Promise.all(
        batch.map(async (it) => {
          try {
            const cached = await invoke<string>("get_thumbnail", { path: it.path, size: 160 });
            srcMap.value[it.path] = convertFileSrc(cached);
          } catch {
            srcMap.value[it.path] = convertFileSrc(it.path);
          }
        })
      );
    }
  },
  { immediate: true }
);

function thumbUrl(item: ImageItem): string {
  if (item.type === "clipboard") return store.clipboardUrl ?? "";
  return srcMap.value[item.path] || convertFileSrc(item.path);
}

const thumbs = computed(() => store.images);

watch(
  () => store.currentIndex,
  async (idx) => {
    await nextTick();
    const el = strip.value?.querySelector<HTMLElement>(`[data-idx="${idx}"]`);
    el?.scrollIntoView({ behavior: "smooth", inline: "center", block: "nearest" });
  }
);

function onWheel(e: WheelEvent) {
  if (!strip.value) return;
  e.preventDefault();
  strip.value.scrollLeft += e.deltaY;
}
</script>

<template>
  <transition
    enter-active-class="transition-transform duration-150 ease-out"
    enter-from-class="translate-y-full"
    leave-active-class="transition-transform duration-150 ease-in"
    leave-to-class="translate-y-full"
  >
    <footer
      v-show="store.filmstripVisible && store.hasImages"
      ref="strip"
      class="glass z-10 flex h-[70px] items-center gap-2 overflow-x-auto overflow-y-hidden border-t border-white/5 px-4"
      @wheel="onWheel"
    >
      <div
        v-for="(item, idx) in thumbs"
        :key="item.path || item.name"
        :data-idx="idx"
        class="group relative flex h-full shrink-0 cursor-pointer items-center py-2.5"
        :title="item.name"
        @click="store.select(idx)"
      >
        <img
          :src="thumbUrl(item)"
          loading="lazy"
          decoding="async"
          draggable="false"
          class="h-full max-w-[140px] rounded-lg object-contain transition-all duration-150 group-hover:opacity-100"
          :class="
            idx === store.currentIndex
              ? 'opacity-100 ring-2 ring-accent shadow-glow'
              : 'opacity-40 ring-1 ring-white/10 group-hover:opacity-75'
          "
        />
        <span
          v-if="idx === store.currentIndex"
          class="absolute bottom-0.5 left-1/2 -translate-x-1/2 rounded-full bg-accent-deep px-1.5 text-[9px] font-medium text-white shadow-glow"
          >{{ idx + 1 }}</span
        >
      </div>
    </footer>
  </transition>
</template>
