import { useEffect } from "react";
import { getBackend } from "../ipc";

/** 画面全体を使うもの（ダイアログ、設定）を開いている間は、サイト用 WebView を隠してもらう（architecture.md §2.4） */
export function useOverlay(open: boolean): void {
  useEffect(() => {
    if (!open) return;
    void getBackend().then((b) => b.setOverlay(true));
    return () => void getBackend().then((b) => b.setOverlay(false));
  }, [open]);
}
