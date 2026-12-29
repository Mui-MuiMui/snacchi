import type { AdapterApi, ResolveResult, SiteId } from "../protocol";
import { PROTOCOL_VERSION } from "../protocol";
import { hasPageBehind, isReading } from "./any-page";
import type { Bell } from "./bell";
import { drawn } from "./drawn";
import type { Likes } from "./likes";
import { pageIcons } from "./page-icons";
import { isCovered, watchOpened } from "./opened";
import { swipeFree } from "./swipe";
import { takeBackRightClick } from "./take-back-right-click";
import { Typed } from "./typed";
import { handOverWheel } from "./wheel";

interface Reader {
  site: SiteId;
  pagePost(loc: Location): string | null; // そのページが開いている投稿。一覧なら null
  resolveAt(doc: Document, x: number, y: number): ResolveResult;
  textAt(doc: Document, x: number, y: number): string | null;
  nameAt(doc: Document, x: number, y: number): string | null;
  thumbAt?(doc: Document, x: number, y: number): string | null; // 画像を保存しないサイトは持たない
  bell?: Bell; // 未読の通知を数えられるサイトだけ
  likes?: Likes; // いいねの保存に対応するサイトだけ
}

// ログインした画面の作りを確かめられないサイト。
// 書きかけなどは、URL を指定したカラムと同じ見分け方にする
export function installUnseen(win: Window & typeof globalThis, reader: Reader): void {
  const w = win as Window & { __snacchi?: AdapterApi };
  if (w.__snacchi) return;
  const doc = win.document;
  const typed = new Typed(win);
  const covered = (): boolean => isCovered(win, hasPageBehind);
  const opened = watchOpened(win, reader.pagePost, hasPageBehind);
  takeBackRightClick(win);
  const columnsMoving = handOverWheel(win, () => false, covered);
  const { likes } = reader;
  w.__snacchi = {
    protocol: PROTOCOL_VERSION,
    site: reader.site,
    resolveAt: (x, y) => reader.resolveAt(doc, x, y),
    textAt: (x, y) => reader.textAt(doc, x, y),
    nameAt: (x, y) => reader.nameAt(doc, x, y),
    thumbAt: (x, y) => reader.thumbAt?.(doc, x, y) ?? null,
    newItems: () => (reader.bell ? reader.bell.count() : 0), // 数えないサイトは 0。null だと、アプリが聞き続ける
    refresh: () => (typed.mayHaveDraft() || opened() || isReading(win) ? "busy" : "reload"),
    hasDraft: () => typed.hasDraft(),
    swipeFree: (x, y) => swipeFree(doc, x, y, covered()),
    columnsMoving,
    drawn: () => drawn(win),
    icons: () => pageIcons(win.document),
    ...(likes ? { takeLiked: () => likes.take() } : {}),
  };
}
