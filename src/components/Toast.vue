<script setup lang="ts">
import { useToastStore } from "../stores/toast";

const toast = useToastStore();
</script>

<template>
  <div class="pointer-events-none fixed bottom-8 left-1/2 z-[200] flex -translate-x-1/2 flex-col items-center gap-2">
    <transition-group
      enter-active-class="transition-all duration-200 ease-out"
      enter-from-class="opacity-0 translate-y-2 scale-95"
      leave-active-class="transition-all duration-150"
      leave-to-class="opacity-0 translate-y-1"
    >
      <div
        v-for="m in toast.msgs"
        :key="m.id"
        class="glass rounded-full border px-5 py-2 text-xs shadow-2xl"
        :class="
          m.type === 'error'
            ? 'border-red-400/40 text-red-300'
            : 'border-accent/40 text-neutral-100'
        "
      >
        {{ m.text }}
      </div>
    </transition-group>
  </div>
</template>
