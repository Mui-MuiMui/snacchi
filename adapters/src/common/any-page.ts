import { isShown } from "./refresh";

// どんな作りか決めつけられないページの見分け

// 画面を覆うものの後ろに、別の中身があるか。なければ、覆っているのではなく、ページ全体を固定して置く作り
export function hasPageBehind(cover: Element): boolean {
  const { innerWidth: w, innerHeight: h } = cover.ownerDocument.defaultView!;
  for (let e = cover; e.parentElement; e = e.parentElement) {
    for (const s of Array.from(e.parentElement.children)) {
      if (s === e || !(s instanceof HTMLElement) || !isShown(s) || !s.textContent?.trim()) continue;
      const r = s.getBoundingClientRect();
      if (r.width * r.height >= (w * h) / 2) return true;
    }
  }
  return false;
}

// 下へ読み進めているか。ページ全体ではなく、中の箱を送る作りのサイトもある
export function isReading(win: Window): boolean {
  const far = win.innerHeight / 2;
  if (win.scrollY > far) return true;
  let e = win.document.elementFromPoint(win.innerWidth / 2, win.innerHeight / 2);
  for (; e; e = e.parentElement) if (e.scrollTop > far) return true;
  return false;
}
