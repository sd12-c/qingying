<script setup lang="ts">
import { computed } from "vue";
import { useViewerStore } from "../stores/viewer";
import AppIcon from "./AppIcon.vue";

const store = useViewerStore();

function fmtSize(bytes: number): string {
  if (!bytes) return "-";
  const units = ["B", "KB", "MB", "GB"];
  let v = bytes;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

function fmtTime(sec?: number | null): string {
  if (!sec) return "-";
  return new Date(sec * 1000).toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

const ext = computed(() => {
  const cur = store.current;
  if (!cur) return "";
  if (cur.type === "clipboard") return "CLIPBOARD";
  const dot = cur.name.lastIndexOf(".");
  return dot >= 0 ? cur.name.slice(dot + 1).toUpperCase() : "";
});

const megapixels = computed(() => {
  if (!store.imgW || !store.imgH) return "";
  return `${((store.imgW * store.imgH) / 1e6).toFixed(1)} MP`;
});

function exifDate(s?: string | null): string {
  if (!s) return "-";
  return s.replace(/^(\d{4}):(\d{2}):(\d{2})/, "$1-$2-$3");
}

async function copyPath() {
  const cur = store.current;
  if (!cur?.path) return;
  await navigator.clipboard.writeText(cur.path);
}
</script>

<template>
  <transition
    enter-active-class="transition-transform duration-150 ease-out"
    enter-from-class="translate-x-full"
    leave-active-class="transition-transform duration-150 ease-in"
    leave-to-class="translate-x-full"
  >
    <aside
      v-show="store.sidePanelOpen"
      class="glass z-50 flex w-[300px] shrink-0 flex-col border-l border-white/10 shadow-2xl shadow-black/40"
    >
      <div class="flex h-12 items-center justify-between px-4">
        <span class="text-[11px] font-medium uppercase tracking-[0.2em] text-neutral-400">图片信息</span>
        <button
          class="rounded-full p-1.5 text-neutral-500 transition-all hover:bg-accent/20 hover:text-accent-light"
          title="关闭面板 (I)"
          @click="store.toggleSidePanel()"
        >
          <AppIcon name="x" :size="14" />
        </button>
      </div>

      <div class="flex-1 overflow-y-auto px-4 pb-4">
        <template v-if="store.current">
          <!-- 基本信息 -->
          <section class="info-group">
            <h3 class="info-title">基本信息</h3>
            <dl>
              <div class="info-row">
                <dt>文件名</dt>
                <dd class="truncate" :title="store.current.name">{{ store.current.name }}</dd>
              </div>
              <div class="info-row">
                <dt>格式</dt>
                <dd>{{ ext }}</dd>
              </div>
              <div class="info-row">
                <dt>尺寸</dt>
                <dd v-if="store.imgW">{{ store.imgW }} × {{ store.imgH }} <span class="text-neutral-500">{{ megapixels }}</span></dd>
                <dd v-else>-</dd>
              </div>
              <div class="info-row">
                <dt>文件大小</dt>
                <dd>{{ store.fileInfo ? fmtSize(store.fileInfo.size) : "-" }}</dd>
              </div>
              <div class="info-row">
                <dt>修改时间</dt>
                <dd>{{ store.fileInfo ? fmtTime(store.fileInfo.modified) : "-" }}</dd>
              </div>
              <div class="info-row items-start">
                <dt class="pt-0.5">路径</dt>
                <dd class="break-all">
                  <template v-if="store.current.path">
                    <button
                      class="break-all text-left text-accent-light transition-opacity hover:opacity-70"
                      title="点击复制完整路径"
                      @click="copyPath"
                    >
                      {{ store.current.path }}
                    </button>
                  </template>
                  <template v-else>剪贴板粘贴</template>
                </dd>
              </div>
            </dl>
          </section>

          <!-- 拍摄信息（EXIF） -->
          <section v-if="store.exif" class="info-group">
            <h3 class="info-title">拍摄信息 (EXIF)</h3>
            <dl>
              <div class="info-row">
                <dt>相机</dt>
                <dd class="truncate">
                  {{ [store.exif.make, store.exif.model].filter(Boolean).join(" ") || "-" }}
                </dd>
              </div>
              <div v-if="store.exif.lens" class="info-row">
                <dt>镜头</dt>
                <dd class="truncate" :title="store.exif.lens">{{ store.exif.lens }}</dd>
              </div>
              <div class="info-row">
                <dt>拍摄时间</dt>
                <dd>{{ exifDate(store.exif.dateTime) }}</dd>
              </div>
              <div class="info-row">
                <dt>光圈</dt>
                <dd>{{ store.exif.fNumber || "-" }}</dd>
              </div>
              <div class="info-row">
                <dt>快门</dt>
                <dd>{{ store.exif.exposureTime || "-" }}</dd>
              </div>
              <div class="info-row">
                <dt>ISO</dt>
                <dd>{{ store.exif.iso ?? "-" }}</dd>
              </div>
              <div class="info-row">
                <dt>焦距</dt>
                <dd>
                  {{ store.exif.focalLength || "-" }}
                  <span v-if="store.exif.focalLength35mm" class="text-neutral-500"
                    >(等效 {{ store.exif.focalLength35mm }})</span
                  >
                </dd>
              </div>
              <div v-if="store.exif.software" class="info-row">
                <dt>软件</dt>
                <dd class="truncate">{{ store.exif.software }}</dd>
              </div>
              <div v-if="store.exif.gps" class="info-row items-start">
                <dt class="pt-0.5">GPS 位置</dt>
                <dd class="break-all">{{ store.exif.gps }}</dd>
              </div>
            </dl>
          </section>

          <div
            v-else-if="store.current.type === 'file'"
            class="rounded-lg bg-white/5 px-3 py-2 text-center text-tiny text-neutral-500"
          >
            该图片不含 EXIF 拍摄信息
          </div>

          <!-- 快捷键提示 -->
          <section class="info-group mt-auto">
            <h3 class="info-title">快捷键</h3>
            <div class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-tiny text-neutral-400">
              <span class="key">← / →</span><span>上一张 / 下一张</span>
              <span class="key">滚轮</span><span>以光标为中心缩放</span>
              <span class="key">+ / -</span><span>放大 / 缩小</span>
              <span class="key">0</span><span>适应窗口</span>
              <span class="key">1</span><span>原始大小</span>
              <span class="key">R / L</span><span>右旋 / 左旋</span>
              <span class="key">F</span><span>全屏</span>
              <span class="key">I</span><span>信息面板</span>
              <span class="key">Del</span><span>从列表移除</span>
              <span class="key">Ctrl+V</span><span>粘贴剪贴板图片</span>
              <span class="key">Ctrl+O</span><span>打开图片</span>
              <span class="key">E</span><span>进入 / 退出编辑</span>
              <span class="key">Ctrl+S</span><span>保存编辑结果</span>
              <span class="key">Ctrl+B</span><span>批量处理</span>
              <span class="key">右键</span><span>快捷菜单</span>
            </div>
          </section>
        </template>

        <div v-else class="pt-10 text-center text-tiny text-neutral-500">尚未打开图片</div>
      </div>
    </aside>
  </transition>
</template>

<style scoped>
.info-group {
  @apply mb-5 rounded-xl border border-white/5 bg-white/[0.02] px-3.5 py-3;
}
.info-title {
  @apply mb-2 text-[10px] font-medium uppercase tracking-[0.18em] text-accent-light/80;
}
html:not(.dark) .info-title {
  @apply text-accent-deep/80;
}
.info-row {
  @apply flex items-start justify-between gap-3 py-1 text-tiny;
}
.info-row dt {
  @apply shrink-0 text-neutral-500;
}
.info-row dd {
  @apply text-right text-neutral-200;
}
html:not(.dark) .info-row dd {
  @apply text-neutral-700;
}
html:not(.dark) .info-group {
  @apply border-black/5 bg-black/[0.015];
}
.key {
  @apply rounded bg-accent/20 px-1.5 text-center font-mono text-[10px] text-accent-light;
}
html:not(.dark) .key {
  @apply bg-accent/20 text-accent-deep;
}
</style>

