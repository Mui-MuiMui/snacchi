const COUNT = /\d[\d,]*/;
// Bluesky の下のナビは、a ではなく href のない箱。名前は、表示の言語によらず英語
const LINK = 'a[href="/notifications"], [role="navigation"] [role="link"][aria-label="Notifications"]';
const SETTLE_MS = 20_000; // 読み込んだ直後は、数字が付く前のことがある

// サイトの「通知」のボタンに付いている数字（いいねやフォローも含む）。ボタンがなければ null、数字がなければ 0。
// 一覧の新しい投稿は、更新のたびに並びが変わることがあるので数えない
function bell(links: Element[]): number | null {
  for (const link of links) {
    const n = COUNT.exec(link.textContent ?? "") ?? COUNT.exec(link.getAttribute("aria-label") ?? "");
    if (n) return Number(n[0].replace(/,/g, ""));
  }
  return links.length === 0 ? null : 0;
}

const linksIn = (doc: Document): Element[] => Array.from(doc.querySelectorAll(LINK));

// 未読の通知の数。buttons: 「通知」のボタン。X と Bluesky は、どちらも /notifications へのリンクに数字を付ける
export class Bell {
  private settled = false; // このページで、数字が付いたことがあるか
  private onPage: boolean; // 通知のページにいるか
  private read = 0; // 通知のページを開いたときに付いていた数字。サイトが消すまで残ることがある

  constructor(
    private readonly win: Window,
    private readonly buttons: (doc: Document) => Element[] = linksIn,
  ) {
    this.onPage = this.isNotifications();
  }

  // まだ分からなければ null
  count(): number | null {
    const n = bell(this.buttons(this.win.document));
    if (n) this.settled = true;
    const was = this.onPage;
    this.onPage = this.isNotifications();
    // 利用者が通知を開いた。開き直しただけのページでは、裏の自動更新かもしれないので、読んだことにしない
    if (this.onPage && !was) {
      this.settled = true;
      this.read = n ?? 0;
      return 0;
    }
    if (n !== null && n !== this.read) this.read = 0;
    if (n === null) return this.read > 0 || (this.onPage && this.settled) ? 0 : null;
    if (n === 0) return this.settled || this.win.performance.now() >= SETTLE_MS ? 0 : null;
    return n === this.read ? 0 : n;
  }

  private isNotifications(): boolean {
    return /^\/notifications?(\/|$)/.test(this.win.location.pathname);
  }
}
