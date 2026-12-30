import type { RefreshResult } from "../protocol";

let pressed: HTMLElement | null = null;

// 描かれているか。X は、見えない「新しいポストを表示」をページに置いたままにする
export function isShown(el: HTMLElement): boolean {
  const r = el.getBoundingClientRect();
  return r.width > 1 && r.height > 1 && el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
}

export function isOnScreen(el: HTMLElement): boolean {
  const win = el.ownerDocument.defaultView;
  const r = el.getBoundingClientRect();
  return win !== null && isShown(el) && r.bottom > 0 && r.top < win.innerHeight && r.right > 0 && r.left < win.innerWidth;
}

function isReading(win: Window): boolean {
  return win.scrollY > win.innerHeight / 2;
}

// 書きかけの文があるか。ページを離れると消えるもの
export function isWriting(doc: Document): boolean {
  return Array.from(doc.querySelectorAll<HTMLElement>('textarea, [contenteditable="true"]')).some((el) => {
    const text = el instanceof HTMLTextAreaElement ? el.value : (el.textContent ?? "");
    return text.trim() !== "" && isShown(el);
  });
}

// 1 行の入力欄（GIF の検索など）に打っている間か。検索の欄は使い終わったあとも文字が残るので、入力先になっている欄だけを見る。
// チェックボックスなど、文字を打たないものの selectionStart は null
function isTyping(doc: Document): boolean {
  const at = doc.activeElement;
  return at instanceof HTMLInputElement && at.selectionStart !== null && at.value !== "";
}

// 自動更新。読んでいる途中と、1 行の入力欄に打っている間と、一覧の上に何か開いている間（opened）は一覧を先頭に戻さず、書きかけの文があるときは再読み込みで消さない。
// 前回押した部品がまだ残っていれば、押しても効かなかったので再読み込みに任せる
export function refreshPage(doc: Document, opened: boolean, pill: HTMLElement | null = null): RefreshResult {
  const win = doc.defaultView;
  if (opened || isTyping(doc) || (win && isReading(win))) return "busy";
  if (pill && pill !== pressed) {
    pressed = pill;
    pill.click();
    return "done";
  }
  if (isWriting(doc)) return "busy";
  pressed = null;
  return "reload";
}
