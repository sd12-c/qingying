import { defineStore } from "pinia";

export type DialogKind =
  | null
  | "batch"
  | "stitch"
  | "pdfBuild"
  | "pdfExtract"
  | "association";

export interface AssocStatus {
  menuRegistered: boolean;
  progIdExists: boolean;
}

export const useUiStore = defineStore("ui", {
  state: () => ({
    dialog: null as DialogKind,
    contextMenu: null as null | { x: number; y: number },
    assoc: { menuRegistered: false, progIdExists: false } as AssocStatus,
    busy: false,
  }),
  actions: {
    openDialog(kind: Exclude<DialogKind, null>) {
      this.dialog = kind;
      this.contextMenu = null;
    },
    closeDialog() {
      if (!this.busy) this.dialog = null;
    },
    showMenu(x: number, y: number) {
      this.contextMenu = { x, y };
    },
    hideMenu() {
      this.contextMenu = null;
    },
  },
});
