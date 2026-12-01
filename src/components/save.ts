import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { useEditorStore } from "../stores/editor";
import { useViewerStore } from "../stores/viewer";
import { useToastStore } from "../stores/toast";

const FORMATS = ["jpg", "jpeg", "png", "webp"];

/** 保存编辑结果：另存 / 覆盖原文件 */
export async function saveEdit() {
  const editor = useEditorStore();
  const viewer = useViewerStore();
  const toast = useToastStore();

  if (!editor.isDirty || editor.saving) return;
  const cur = viewer.current;
  if (!cur || cur.type !== "file") return;

  editor.saving = true;
  try {
    const srcExt = cur.name.includes(".")
      ? cur.name.split(".").pop()!.toLowerCase()
      : "png";
    const dot = cur.path.lastIndexOf(".");
    const base = dot > 0 ? cur.path.slice(0, dot) : cur.path;
    const suggested = `${base}_edited.${FORMATS.includes(srcExt) ? srcExt : "png"}`;

    const dest = await saveDialog({
      defaultPath: suggested,
      filters: [
        { name: "图片", extensions: ["jpg", "png", "webp"] },
      ],
    });
    if (!dest) return;

    const destExt = dest.includes(".")
      ? dest.split(".").pop()!.toLowerCase()
      : "png";
    const session = editor.buildSession() as Record<string, unknown> & {
      output: { dest: string; format: string; quality: number };
    };
    if (!session) return;
    session.output.dest = dest;
    session.output.format = destExt === srcExt ? "same" : destExt;

    await invoke("export_edited", { session });
    toast.show("已保存编辑结果");

    const isOverwrite = dest === cur.path;
    editor.exitEdit();
    if (isOverwrite) {
      // 覆盖原文件：刷新显示与元信息
      viewer.reloadCurrent();
    }
  } catch (e) {
    toast.show(`导出失败：${e}`, "error");
  } finally {
    editor.saving = false;
  }
}
