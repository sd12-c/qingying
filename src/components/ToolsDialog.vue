<script setup lang="ts">
import { computed, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { open as openFileDialog, save as saveFileDialog } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { useViewerStore } from "../stores/viewer";
import { useUiStore } from "../stores/ui";
import { useToastStore } from "../stores/toast";
import GlassDialog from "./GlassDialog.vue";
import AppIcon from "./AppIcon.vue";

const viewer = useViewerStore();
const ui = useUiStore();
const toast = useToastStore();

const IMAGE_FILTERS = [
  { name: "图片文件", extensions: ["jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff"] },
];

const kind = computed(() => ui.dialog);
const title = computed(() =>
  kind.value === "stitch" ? "长图拼接" : kind.value === "pdfBuild" ? "图片转 PDF" : "PDF 拆图"
);
const subtitle = computed(() =>
  kind.value === "stitch"
    ? "纵向 / 横向拼接多张图片，可设置间距、背景色与边框留白"
    : kind.value === "pdfBuild"
      ? "多张图片合并为单个 PDF，支持页面随图或 A4 版式"
      : "提取 PDF 内嵌图片流（DCTDecode / FlateDecode）并导出为高清图片"
);

const files = ref<string[]>(viewer.images.filter((f) => f.type === "file").map((f) => f.path));
const direction = ref("vertical");
const gap = ref(0);
const background = ref("#FFFFFF");
const page = ref("a4");
const margin = ref(10);
const pdfPath = ref("");
const outDir = ref(defaultDir());
const resultFiles = ref<string[]>([]);

function defaultDir(): string {
  const p = viewer.current?.path || "";
  const i = Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/"));
  const base = i > 0 ? p.slice(0, i) : "";
  return base ? `${base}\\qingying_output` : "qingying_output";
}

function displayName(p: string) {
  return p.split(/[\\/]/).pop() || p;
}

async function addFiles() {
  const picked = await openFileDialog({ multiple: true, filters: IMAGE_FILTERS });
  if (Array.isArray(picked)) {
    for (const f of picked) if (!files.value.includes(f)) files.value.push(f);
  }
}

function move(idx: number, delta: number) {
  const j = idx + delta;
  if (j < 0 || j >= files.value.length) return;
  const arr = files.value.slice();
  [arr[idx], arr[j]] = [arr[j], arr[idx]];
  files.value = arr;
}

async function pickPdf() {
  const p = await openFileDialog({ multiple: false, filters: [{ name: "PDF 文档", extensions: ["pdf"] }] });
  if (typeof p === "string") pdfPath.value = p;
}

async function pickDir() {
  const d = await openFileDialog({ directory: true });
  if (typeof d === "string") outDir.value = d;
}

async function openOut() {
  if (!outDir.value) return;
  try {
    await openPath(outDir.value);
  } catch {
    /* 忽略 */
  }
}

async function run() {
  if (ui.busy) return;
  ui.busy = true;
  resultFiles.value = [];
  try {
    if (kind.value === "stitch") {
      if (!files.value.length) throw new Error("请先添加图片");
      const dest = await saveFileDialog({
        defaultPath: `${defaultDir()}\\stitch.png`,
        filters: [{ name: "图片", extensions: ["png", "jpg", "webp"] }],
      });
      if (!dest) return;
      await invoke("stitch_images", {
        cfg: {
          files: files.value,
          direction: direction.value,
          gap: gap.value,
          background: background.value,
          dest,
        },
      });
      toast.show(`拼接完成：${displayName(dest)}`);
    } else if (kind.value === "pdfBuild") {
      if (!files.value.length) throw new Error("请先添加图片");
      const dest = await saveFileDialog({
        defaultPath: `${defaultDir()}\\images.pdf`,
        filters: [{ name: "PDF 文档", extensions: ["pdf"] }],
      });
      if (!dest) return;
      await invoke("images_to_pdf", {
        cfg: { files: files.value, page: page.value, margin: margin.value, dest },
      });
      toast.show(`PDF 已生成：${displayName(dest)}`);
    } else {
      if (!pdfPath.value) throw new Error("请先选择 PDF 文件");
      if (!outDir.value) throw new Error("请选择输出目录");
      const list = await invoke<string[]>("pdf_extract_images", {
        cfg: { pdf: pdfPath.value, outDir: outDir.value },
      });
      resultFiles.value = list;
      toast.show(`提取完成，共 ${list.length} 张图片`);
    }
  } catch (e) {
    toast.show(`${title.value}失败：${e}`, "error");
  } finally {
    ui.busy = false;
  }
}
</script>

<template>
  <GlassDialog
    :title="title"
    :subtitle="subtitle"
    width="600px"
    :closable="!ui.busy"
    @close="ui.closeDialog()"
  >
    <!-- PDF 拆图 -->
    <template v-if="kind === 'pdfExtract'">
      <div class="space-y-4">
        <div>
          <label class="qy-label">PDF 文件</label>
          <div class="flex gap-2">
            <input :value="pdfPath || '未选择'" class="qy-input flex-1" readonly :title="pdfPath" />
            <button class="qy-btn qy-btn-ghost shrink-0 !px-3" @click="pickPdf">选择…</button>
          </div>
        </div>
        <div>
          <label class="qy-label">输出目录</label>
          <div class="flex gap-2">
            <input v-model="outDir" class="qy-input flex-1" />
            <button class="qy-btn qy-btn-ghost shrink-0 !px-3" @click="pickDir">选择…</button>
          </div>
        </div>
        <p class="qy-card text-[11px] leading-relaxed text-neutral-400">
          采用字节流扫描提取内嵌图片：JPEG 流原样导出（保持原始画质），FlateDecode 原始像素流重建为 PNG。
          纯矢量绘制或使用了对象流压缩的 PDF 可能无法提取。
        </p>
        <div v-if="resultFiles.length" class="qy-card max-h-40 overflow-y-auto text-[11px] text-neutral-300">
          <div class="qy-section-title">提取结果（{{ resultFiles.length }}）</div>
          <div v-for="f in resultFiles" :key="f" class="truncate py-0.5" :title="f">{{ displayName(f) }}</div>
        </div>
      </div>
    </template>

    <!-- 拼接 / 转 PDF 共用文件列表 -->
    <template v-else>
      <div class="space-y-4">
        <div>
          <div class="mb-1.5 flex items-center justify-between">
            <label class="qy-label !mb-0">图片顺序（{{ files.length }} 张）</label>
            <div class="flex gap-1.5">
              <button class="qy-chip !py-1" @click="addFiles"><AppIcon name="plus" :size="12" /> 添加</button>
              <button class="qy-chip !py-1" @click="files = []">清空</button>
            </div>
          </div>
          <div class="qy-card max-h-44 space-y-1 overflow-y-auto">
            <div v-if="!files.length" class="text-[11px] text-neutral-600">当前目录没有图片，请点击「添加」</div>
            <div
              v-for="(f, i) in files"
              :key="f"
              class="flex items-center gap-2 rounded-lg bg-white/5 px-2 py-1.5 text-[11px] text-neutral-300"
            >
              <span class="w-5 shrink-0 tabular-nums text-neutral-600">{{ i + 1 }}</span>
              <span class="min-w-0 flex-1 truncate" :title="f">{{ displayName(f) }}</span>
              <button class="text-neutral-500 hover:text-accent-light" title="上移" @click="move(i, -1)"><AppIcon name="arrowUp" :size="12" /></button>
              <button class="text-neutral-500 hover:text-accent-light" title="下移" @click="move(i, 1)"><AppIcon name="arrowDown" :size="12" /></button>
              <button class="text-neutral-500 hover:text-red-400" title="移除" @click="files.splice(i, 1)"><AppIcon name="x" :size="12" /></button>
            </div>
          </div>
        </div>

        <!-- 拼接参数 -->
        <div v-if="kind === 'stitch'" class="qy-card space-y-3">
          <h3 class="qy-section-title">拼接参数</h3>
          <div class="flex gap-1.5">
            <button class="qy-chip" :class="{ 'qy-chip-on': direction === 'vertical' }" @click="direction = 'vertical'">纵向拼接</button>
            <button class="qy-chip" :class="{ 'qy-chip-on': direction === 'horizontal' }" @click="direction = 'horizontal'">横向拼接</button>
          </div>
          <div class="grid grid-cols-2 gap-3">
            <div>
              <label class="qy-label">图片间距 (px)</label>
              <input v-model.number="gap" class="qy-input" type="number" min="0" max="200" />
            </div>
            <div>
              <label class="qy-label">背景颜色</label>
              <input v-model="background" type="color" class="qy-input h-9 w-full" />
            </div>
          </div>
          <p class="text-[10px] leading-relaxed text-neutral-500">各图按最大宽度 / 高度居中对齐，导出为 PNG / JPG / WebP。</p>
        </div>

        <!-- PDF 参数 -->
        <div v-else class="qy-card space-y-3">
          <h3 class="qy-section-title">页面版式</h3>
          <div class="flex gap-1.5">
            <button class="qy-chip" :class="{ 'qy-chip-on': page === 'a4' }" @click="page = 'a4'">A4 页面</button>
            <button class="qy-chip" :class="{ 'qy-chip-on': page === 'fit' }" @click="page = 'fit'">页面随图</button>
          </div>
          <div>
            <div class="mb-1 flex justify-between text-[11px]">
              <span class="text-neutral-400">页边距</span><span class="text-accent-light">{{ margin }} mm</span>
            </div>
            <input v-model.number="margin" class="qy-range" type="range" min="0" max="40" step="1" />
          </div>
          <p class="text-[10px] leading-relaxed text-neutral-500">每张图片独占一页，按 96 DPI 换算尺寸并等比居中，JPEG 流直接嵌入。</p>
        </div>
      </div>
    </template>

    <template #footer>
      <div class="flex items-center justify-between gap-3">
        <button v-if="kind === 'pdfExtract'" class="qy-btn qy-btn-ghost" :disabled="!resultFiles.length" @click="openOut">
          <AppIcon name="folderOpen" :size="14" /> 打开输出目录
        </button>
        <span v-else class="text-[10px] text-neutral-600">输出文件在点击执行后选择</span>
        <button class="qy-btn qy-btn-primary" :disabled="ui.busy" @click="run">
          <AppIcon name="play" :size="14" /> {{ ui.busy ? "处理中…" : "执行" }}
        </button>
      </div>
    </template>
  </GlassDialog>
</template>
