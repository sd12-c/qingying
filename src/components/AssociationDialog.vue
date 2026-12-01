<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { useUiStore } from "../stores/ui";
import { useToastStore } from "../stores/toast";
import GlassDialog from "./GlassDialog.vue";

const ui = useUiStore();
const toast = useToastStore();
const status = ref({ menuRegistered: false, progIdExists: false });
const busy = ref(false);

async function refresh() {
  try {
    status.value = await invoke("get_association_status");
    ui.assoc = status.value;
  } catch {
    /* 忽略 */
  }
}
onMounted(refresh);

async function register() {
  busy.value = true;
  try {
    await invoke("register_associations");
    toast.show("已注册右键菜单与打开方式");
    await refresh();
  } catch (e) {
    toast.show(`注册失败：${e}`, "error");
  } finally {
    busy.value = false;
  }
}

async function unregister() {
  busy.value = true;
  try {
    await invoke("unregister_associations");
    toast.show("已移除右键菜单与打开方式");
    await refresh();
  } catch (e) {
    toast.show(`移除失败：${e}`, "error");
  } finally {
    busy.value = false;
  }
}

async function openSettings() {
  try {
    await invoke("open_default_apps_settings");
  } catch (e) {
    toast.show(`打开设置失败：${e}`, "error");
  }
}

async function clearCache() {
  try {
    await invoke("clear_thumbnail_cache");
    toast.show("缩略图缓存已清空");
  } catch (e) {
    toast.show(`清理失败：${e}`, "error");
  }
}
</script>

<template>
  <GlassDialog
    title="系统集成"
    subtitle="右键菜单关联、打开方式注册与缓存管理"
    width="520px"
    @close="ui.closeDialog()"
  >
    <div class="space-y-4">
      <div class="qy-card">
        <h3 class="qy-section-title">当前状态</h3>
        <div class="space-y-2 text-[12px]">
          <div class="flex items-center justify-between">
            <span class="text-neutral-400">右键菜单「使用清映查看」</span>
            <span :class="status.menuRegistered ? 'text-accent-light' : 'text-neutral-600'">
              {{ status.menuRegistered ? "已注册" : "未注册" }}
            </span>
          </div>
          <div class="flex items-center justify-between">
            <span class="text-neutral-400">打开方式（ProgId）</span>
            <span :class="status.progIdExists ? 'text-accent-light' : 'text-neutral-600'">
              {{ status.progIdExists ? "已注册" : "未注册" }}
            </span>
          </div>
        </div>
        <p class="mt-3 text-[10px] leading-relaxed text-neutral-500">
          支持 JPG / PNG / GIF / BMP / WebP / TIFF / SVG / HEIC 等格式。注册写入当前用户注册表（HKCU），
          无需管理员权限；便携版移动位置后请重新注册一次。
        </p>
      </div>

      <div class="flex flex-wrap gap-2">
        <button class="qy-btn qy-btn-primary" :disabled="busy" @click="register">注册关联</button>
        <button class="qy-btn qy-btn-ghost" :disabled="busy || !status.menuRegistered" @click="unregister">移除关联</button>
        <button class="qy-btn qy-btn-ghost" @click="openSettings">设为默认应用…</button>
      </div>

      <div class="qy-card">
        <h3 class="qy-section-title">性能与缓存</h3>
        <p class="mb-3 text-[11px] leading-relaxed text-neutral-400">
          缩略图会按「路径 + 修改时间 + 尺寸」缓存到系统缓存目录，重复浏览不再重新解码；
          超过 2400 万像素的大图会生成降采样预览以加速渲染。
        </p>
        <button class="qy-btn qy-btn-ghost" @click="clearCache">清空缩略图缓存</button>
      </div>
    </div>

    <template #footer>
      <div class="flex justify-end">
        <button class="qy-btn qy-btn-ghost" @click="ui.closeDialog()">关闭</button>
      </div>
    </template>
  </GlassDialog>
</template>
