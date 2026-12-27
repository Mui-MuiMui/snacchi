export const OVERLAY = 'dialog, [role="dialog"], [aria-modal="true"]';

// 「戻る」のあと、自動更新を見送る時間
const SETTLE_MS = 60_000;

// 一覧の上に、投稿や画像を開いているか。このとき再読み込みすると、閉じて戻る先の一覧が先頭からになる。
// 一覧の位置は scrollY では分からない（Pommu は、開いている間 0 になる）。
// postOf: そのページが開いている投稿や画像の見分け。一覧なら null。
// 最初からその投稿のページだったカラムは、戻る先の一覧がないので数えない
// 開いている間に見送った更新は、戻ったとたんに番が来る。読んでいた位置が先頭に戻らないように、「戻る」のあともしばらく開いているとみなす
// counts: watchCover と同じ
export function watchOpened(win: Window, postOf: (loc: Location) => string | null, counts?: (cover: Element) => boolean): () => boolean {
  const landed = postOf(win.location);
  const coverOpened = watchCover(win, counts);
  let cameBack = -Infinity;
  win.addEventListener("popstate", () => (cameBack = Date.now()));
  return () => {
    const now = postOf(win.location);
    return (now !== null && now !== landed) || Date.now() - cameBack < SETTLE_MS || coverOpened();
  };
}

// 利用者が開いたもので、画面が覆われているか。ページに触る前から出ていたもの（サイトのお知らせなど）は数えない。
// 数えると、見ていないカラムの自動更新が、閉じるまで止まる
export function watchCover(win: Window, counts?: (cover: Element) => boolean): () => boolean {
  let touched = false;
  let notice: Element | null = null; // 触る前から出ていたもの
  const touch = (): void => {
    const cover = coverOf(win, counts);
    if (!touched) notice = cover;
    else if (cover !== notice) notice = null; // 閉じたあと、サイトが同じ要素を使い回しても数える
    touched = true;
  };
  for (const type of ["pointerdown", "keydown"]) win.addEventListener(type, touch, { capture: true, passive: true });
  return () => {
    const cover = coverOf(win, counts);
    return touched && cover !== null && cover !== notice;
  };
}

// 画面の真ん中に、ページ全体を覆うものかダイアログが出ているか。URL を変えずに開く画像や投稿欄のため
// counts: 覆っているものを、上に開いたものとみなすか
export function isCovered(win: Window, counts?: (cover: Element) => boolean): boolean {
  return coverOf(win, counts) !== null;
}

function coverOf(win: Window, counts: (cover: Element) => boolean = () => true): Element | null {
  const hit = win.document.elementFromPoint(win.innerWidth / 2, win.innerHeight / 2);
  const dialog = hit?.closest(OVERLAY);
  if (dialog) return dialog;
  for (let e = hit; e && e !== win.document.body; e = e.parentElement) {
    if (win.getComputedStyle(e).position !== "fixed") continue;
    const r = e.getBoundingClientRect();
    if (r.width >= win.innerWidth * 0.9 && r.height >= win.innerHeight * 0.9 && counts(e)) return e;
  }
  return null;
}
