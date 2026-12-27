import type { HomeList } from "../protocol";

// ホーム上部のタブを変えても URL は変わらない。ページ自身がリストを読み込んだ通信から、いま出ているリストの番号を知る。
// 自分からは通信も操作もしない
const LIST_TIMELINE = /\/graphql\/[^/]+\/List\w*Timeline$/;
const FIXED_TABS = 2; // 「おすすめ」と「フォロー中」。ここで届いたリストは、先読みなどなので数えない

function listIdOf(url: URL): string | null {
  if (!LIST_TIMELINE.test(url.pathname)) return null;
  try {
    const { listId } = JSON.parse(url.searchParams.get("variables") ?? "") as { listId?: unknown };
    return typeof listId === "string" && /^\d{1,20}$/.test(listId) ? listId : null;
  } catch {
    return null;
  }
}

export class HomeLists {
  private readonly askedOn = new WeakMap<URL, string>();
  private readonly byTab = new Map<string, string>();

  constructor(private readonly win: Window) {}

  // 通信を始めたとき。タブを押した処理の途中かもしれないので、画面が変わるのを待ってからタブを見る
  asked(url: URL): void {
    if (!listIdOf(url)) return;
    setTimeout(() => {
      const tab = this.tab();
      if (tab) this.askedOn.set(url, tab);
    }, 0);
  }

  // 応答が届いたとき。待つ間にタブを変えていたら、どちらのリストか分からないので覚えない
  answered(url: URL): void {
    const id = listIdOf(url);
    const now = this.tab();
    if (id && now && this.askedOn.get(url) === now) this.byTab.set(now, id);
  }

  shown(): HomeList | null {
    const tab = this.tab();
    return tab ? { id: this.byTab.get(tab) ?? null } : null;
  }

  // 選んでいるリストのタブの見分け。並べ替えや名前の変更のあとに取り違えないよう、位置と名前の両方を見る
  private tab(): string | null {
    if (!/^\/(home\/?)?$/.test(this.win.location.pathname)) return null;
    const tabs = Array.from(this.win.document.querySelectorAll('[role="tab"]'));
    const at = tabs.findIndex((t) => t.getAttribute("aria-selected") === "true");
    return at < FIXED_TABS ? null : `${at}:${tabs[at]?.textContent ?? ""}`;
  }
}
