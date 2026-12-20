import { useEffect } from "react";
import { getBackend } from "../ipc";

/** サイトの上には何も重ねられない（architecture.md §2.4）ので、重ねて描くものを開いている間はサイト用 WebView を隠してもらう */
export function useOverlay(open: boolean): void {
  useEffect(() => {
    if (!open) return;
    void getBackend().then((b) => b.setOverlay(true));
    return () => void getBackend().then((b) => b.setOverlay(false));
  }, [open]);
}
