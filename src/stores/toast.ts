import { defineStore } from "pinia";

interface ToastMsg {
  id: number;
  text: string;
  type: "info" | "error" | "success";
}

export const useToastStore = defineStore("toast", {
  state: () => ({
    msgs: [] as ToastMsg[],
    _seq: 0,
  }),
  actions: {
    show(text: string, type: ToastMsg["type"] = "success") {
      const id = ++this._seq;
      this.msgs.push({ id, text, type });
      setTimeout(() => {
        this.msgs = this.msgs.filter((m) => m.id !== id);
      }, 3200);
    },
  },
});
