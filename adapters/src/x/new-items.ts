import { isOnScreen, isShown } from "../common/refresh";
import { postLinkOf } from "./resolve";

// タイムラインの上に出る「新しいポストを表示」「N 件のポストを表示」の部品。文言と属性は X の画面に依存する
const LABEL = /新しいポスト|件のポストを表示|Show (new|\d[\d,]*) posts?/i;
const COUNT = /\d[\d,]*/;

// 件数のない部品は、新着がなくても見えない場所に置かれていることがあるので、画面の中にあるものだけを信じる
export function findPill(doc: Document): HTMLElement | null {
  for (const el of Array.from(doc.querySelectorAll<HTMLElement>('[data-testid="pillLabel"], [role="button"]'))) {
    const text = el.textContent ?? "";
    if (LABEL.test(text) && (COUNT.test(text) ? isShown(el) : isOnScreen(el))) return el;
  }
  return null;
}

export function newItems(doc: Document): number {
  const pill = findPill(doc);
  if (!pill) return 0;
  const n = COUNT.exec(pill.textContent ?? "");
  return n ? Number(n[0].replace(/,/g, "")) : 1; // 件数が書かれていなければ 1 件以上あるとみなす
}

// ホームの一覧として届いた投稿の番号。裏では、届いても画面に描かれないことがある。広告の entryId は promoted-tweet- で始まる
export class Received {
  private readonly ids = new Set<number>();

  onResponse(url: URL, text: string): void {
    if (!/\/Home(Latest)?Timeline$/.test(url.pathname)) return;
    for (const m of text.matchAll(/"entryId":\s*"tweet-(\d+)"/g)) this.ids.add(Number(m[1]));
  }

  stamps(loc: Location): number[] {
    return loc.pathname === "/home" ? [...this.ids] : [];
  }
}

// 一覧に出ている投稿の番号。新しいほど大きいので、新しさの比べ方に使う。
// 53 ビットを超えて下の桁は丸まるが、丸まるのは 1 ミリ秒に満たない差だけ
export function stamps(doc: Document): number[] {
  return Array.from(doc.querySelectorAll("article"), (a) => Number(postLinkOf(a)?.postId ?? NaN));
}
