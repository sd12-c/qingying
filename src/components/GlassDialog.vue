<script setup lang="ts">
import { onBeforeUnmount, onMounted } from "vue";
import AppIcon from "./AppIcon.vue";

const props = withDefaults(
  defineProps<{ title: string; subtitle?: string; width?: string; closable?: boolean }>(),
  { subtitle: "", width: "600px", closable: true }
);
const emit = defineEmits<{ (e: "close"): void }>();

function onKey(e: KeyboardEvent) {
  if (e.key === "Escape") {
    e.stopPropagation();
    emit("close");
  }
}
onMounted(() => window.addEventListener("keydown", onKey, true));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey, true));
</script>

<template>
  <div
    class="fixed inset-0 z-[120] flex items-center justify-center bg-black/60 p-6 backdrop-blur-sm"
    @click.self="props.closable && emit('close')"
  >
    <div
      class="glass flex max-h-[86vh] flex-col overflow-hidden rounded-2xl border border-white/10 shadow-2xl shadow-black/60"
      :style="{ width: props.width, maxWidth: '92vw' }"
    >
      <header class="flex shrink-0 items-start justify-between gap-4 border-b border-white/10 px-5 py-4">
        <div class="min-w-0">
          <h2 class="font-brand text-base font-medium tracking-wide text-neutral-100">{{ props.title }}</h2>
          <p v-if="props.subtitle" class="mt-1 text-[11px] leading-relaxed text-neutral-500">
            {{ props.subtitle }}
          </p>
        </div>
        <button
          v-if="props.closable"
          class="rounded-lg p-1.5 text-neutral-500 transition-colors hover:bg-white/10 hover:text-neutral-200"
          title="关闭 (Esc)"
          @click="emit('close')"
        >
          <AppIcon name="x" :size="16" />
        </button>
      </header>

      <div class="min-h-0 flex-1 overflow-y-auto px-5 py-4">
        <slot />
      </div>

      <footer
        v-if="$slots.footer"
        class="shrink-0 border-t border-white/10 px-5 py-3"
      >
        <slot name="footer" />
      </footer>
    </div>
  </div>
</template>
