import { useEffect } from "react";
import { getBackend } from "../ipc";

/** いま開いている数。設定の上にダイアログが重なることがあるので、最後の 1 つが閉じるまで隠しておく */
let opened = 0;

/** 画面全体を使うもの（ダイアログ、設定）を開いている間は、サイト用 WebView を隠してもらう（architecture.md §2.4） */
export function useOverlay(open: boolean): void {
  useEffect(() => {
    if (!open) return;
    if (opened++ === 0) void getBackend().then((b) => b.setOverlay(true));
    return () => {
      if (--opened === 0) void getBackend().then((b) => b.setOverlay(false));
    };
  }, [open]);
}
