import { OVERLAY } from "./opened";

// 指を置いた場所の横の動きを、サイトが使うか。使わなければ、アプリがカラムの切り替えに使える（Android）。
// 迷ったらサイトに譲る
const EDITING = 'input, textarea, select, video, audio, canvas, [contenteditable="true"], [role="slider"]';
const SLACK = 4;

// viewing: 画像や動画だけを大きく出しているか。拡大した画像を指で動かすので、どこに触れてもサイトのもの
export function swipeFree(doc: Document, x: number, y: number, viewing: boolean): boolean {
  if (viewing) return false;
  const win = doc.defaultView;
  const hit = doc.elementFromPoint(x, y);
  if (!win || !hit) return false;
  const seen = win.visualViewport?.width;
  if (seen !== undefined && seen < doc.documentElement.clientWidth - 1) return false; // 指で拡大して動かしているところ
  if (win.getSelection()?.isCollapsed === false) return false; // 文字を選んでいるところ
  if (hit.closest(EDITING) || hit.closest(OVERLAY)) return false;
  if (isOnVideo(doc, x, y)) return false;
  for (let e: Element | null = hit; e && e !== doc.documentElement; e = e.parentElement) {
    if (movesSideways(win, e)) return false;
  }
  return true;
}

// 動画の上か。サイトは再生ボタンやシークバーを動画に重ねるので、指の下の要素ではなく位置で見る
function isOnVideo(doc: Document, x: number, y: number): boolean {
  return Array.from(doc.querySelectorAll("video")).some((v) => {
    const r = v.getBoundingClientRect();
    return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
  });
}

function movesSideways(win: Window, e: Element): boolean {
  const s = win.getComputedStyle(e);
  // 「横の動きは自分で使う」という宣言（pan-y だけ、none など）
  const touch = s.touchAction || "auto";
  if (touch !== "auto" && touch !== "manipulation" && !/pan-(x|left|right)/.test(touch)) return true;
  return scrollsSideways(win, e);
}

// 横にはみ出した中身を送る部品か（複数の画像、タブの列など）。端まで送ってあっても、そうとみなす
export function scrollsSideways(win: Window, e: Element): boolean {
  const s = win.getComputedStyle(e);
  if (e.scrollWidth <= e.clientWidth + SLACK) return false;
  if (/auto|scroll/.test(s.overflowX)) return true;
  // はみ出した中身を transform で送る作り
  return /hidden|clip/.test(s.overflowX) && Array.from(e.children).some((c) => {
    const t = win.getComputedStyle(c).transform;
    return t !== "" && t !== "none";
  });
}
