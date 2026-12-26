import { isCovered, OVERLAY } from "./opened";
import type { ScrollColumns } from "../protocol";
import { scrollsSideways } from "./swipe";

type Host = { postMessage(message: ScrollColumns): void };

const GESTURE_MS = 250; // 横のホイールがこれより空いたら、次のひと続きとみなす

// 横のホイール（Shift＋ホイールとタッチパッドも）を、サイトが使わない場所ならアプリに渡す（Windows）。
// 誰が使うかは、ひと続きの最初に決める。カラムが動くとポインタの下のものが入れ替わるので、毎回決めると途中で画像が動き出す。
// 返す関数は、ほかのカラムの上で始まった動きが続いていることを、アプリが知らせる口（AdapterApi.columnsMoving）
export function handOverWheel(win: Window, viewing: () => boolean, covered: (win: Window) => boolean = isCovered): () => void {
  const host = (win as Window & { chrome?: { webview?: Host } }).chrome?.webview;
  let columns = false;
  let until = 0;
  let release = 0;

  // 縦のスクロールを待たせないよう、止められるリスナーはカラムが動いている間だけ置く
  const block = (e: WheelEvent): void => {
    if (sideways(e)) e.preventDefault();
  };
  const columnsMoving = (): void => {
    columns = true;
    until = performance.now() + GESTURE_MS;
    win.addEventListener("wheel", block, { capture: true, passive: false });
    win.clearTimeout(release);
    release = win.setTimeout(() => win.removeEventListener("wheel", block, { capture: true }), GESTURE_MS);
  };

  if (host) {
    win.addEventListener(
      "wheel",
      (e) => {
        if (!e.isTrusted || !sideways(e)) return;
        if (performance.now() >= until) columns = wheelFree(win, e.clientX, e.clientY, viewing() || covered(win));
        until = performance.now() + GESTURE_MS;
        if (!columns) return;
        columnsMoving();
        host.postMessage({ type: "scroll_columns", dx: e.deltaX });
      },
      { capture: true, passive: true },
    );
  }
  return columnsMoving;
}

const sideways = (e: WheelEvent): boolean => !e.ctrlKey && Math.abs(e.deltaX) > Math.abs(e.deltaY);

export function wheelFree(win: Window, x: number, y: number, viewing: boolean): boolean {
  if (viewing) return false;
  const hit = win.document.elementFromPoint(x, y);
  if (!hit || hit.closest(OVERLAY)) return false;
  for (let e: Element | null = hit; e && e !== win.document.documentElement; e = e.parentElement) {
    if (scrollsSideways(win, e)) return false;
  }
  return true;
}
