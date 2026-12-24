import type { Drawn } from "../protocol";

const COLUMNS = 8;
const ROWS = 14;

// 画面に文や画像がどれだけ出ているか。画面に等間隔の点を置き、文か画像に当たった数を数える。
// 読み込み中の灰色の仮の箱は、文も画像もないので数えない
export function drawn(win: Window): Drawn {
  let amount = 0;
  for (let row = 0; row < ROWS; row++) {
    for (let col = 0; col < COLUMNS; col++) {
      const hit = win.document.elementFromPoint(((col + 0.5) * win.innerWidth) / COLUMNS, ((row + 0.5) * win.innerHeight) / ROWS);
      if (hit && hasContent(hit)) amount++;
    }
  }
  return { page: win.performance.timeOrigin, amount };
}

function hasContent(el: Element): boolean {
  if (el instanceof HTMLImageElement) return el.complete && el.naturalWidth > 0;
  if (el.closest("svg, video, canvas")) return true;
  return Array.from(el.childNodes).some((n) => n.nodeType === Node.TEXT_NODE && n.textContent?.trim() !== "");
}
