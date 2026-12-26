export const OVERLAY = 'dialog, [role="dialog"], [aria-modal="true"]';

// 一覧の上に、投稿や画像を開いているか。このとき再読み込みすると、閉じて戻る先の一覧が先頭からになる。
// 一覧の位置は scrollY では分からない（Pommu は、開いている間 0 になる）。
// postOf: そのページが開いている投稿や画像の見分け。一覧なら null。
// 最初からその投稿のページだったカラムは、戻る先の一覧がないので数えない
export function watchOpened(win: Window, postOf: (loc: Location) => string | null): () => boolean {
  const landed = postOf(win.location);
  return () => {
    const now = postOf(win.location);
    return (now !== null && now !== landed) || isCovered(win);
  };
}

// 画面の真ん中に、ページ全体を覆うものかダイアログが出ているか。URL を変えずに開く画像や投稿欄のため
// counts: 覆っているものを、上に開いたものとみなすか
export function isCovered(win: Window, counts: (cover: Element) => boolean = () => true): boolean {
  const hit = win.document.elementFromPoint(win.innerWidth / 2, win.innerHeight / 2);
  if (hit?.closest(OVERLAY)) return true;
  for (let e = hit; e && e !== win.document.body; e = e.parentElement) {
    if (win.getComputedStyle(e).position !== "fixed") continue;
    const r = e.getBoundingClientRect();
    if (r.width >= win.innerWidth * 0.9 && r.height >= win.innerHeight * 0.9 && counts(e)) return true;
  }
  return false;
}
