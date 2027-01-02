import tokens from "../../design/tokens.json";
import type { Column } from "./bindings/Column";
import type { ColumnStatus } from "./bindings/ColumnStatus";
import type { ColumnSet } from "./bindings/ColumnSet";
import type { Profile } from "./bindings/Profile";
import type { SharedProfile } from "./bindings/SharedProfile";
import type { SetId } from "./bindings/SetId";
import type { SiteId } from "./bindings/SiteId";
import type { Workspace } from "./bindings/Workspace";
import { plural, tr } from "./lang";

/** カラム本体に何を出すか。`failed` は開発用のギャラリーで失敗の表示を見せるときに使う（本物は `load_error`） */
export type ColumnKind = "live" | "loading" | "suspended" | "discarded" | "login" | "failed";

const LOGIN_PATH = /\/(login|signin|sign_in|i\/flow\/login)(\/|$|\?)/i;

export function columnKind(site: SiteId, status: ColumnStatus | undefined, failed = false): ColumnKind {
  if (failed || status?.load_error) return "failed";
  if (!status) return "loading";
  if (status.lifecycle === "discarded") return "discarded";
  if (status.lifecycle === "suspended") return "suspended";
  if (site !== "web" && isLoggedOut(status)) return "login";
  return status.loading ? "loading" : "live";
}

/** アダプタがログインの有無を教えてくれたらそれに従い、分からないときだけ URL から推測する */
function isLoggedOut(status: ColumnStatus): boolean {
  return status.logged_in === null ? isLoginUrl(status.url) : !status.logged_in;
}

function isLoginUrl(url: string): boolean {
  try {
    return LOGIN_PATH.test(new URL(url).pathname + "/");
  } catch {
    return false;
  }
}

const width = tokens.size["column-width"];
export const COLUMN_WIDTH_DEFAULT = width.default;
export const clampColumnWidth = (px: number): number => Math.round(Math.min(width.max, Math.max(width.min, px)));

/** 暗号化されていない http は、気づけるように残す */
export function displayUrl(url: string): string {
  return url.replace(/^https:\/\//, "").replace(/\/$/, "");
}

/** 同じアカウントのカラムを見分けるための、いまのページ */
export const columnPage = (c: Column, statuses: Record<string, ColumnStatus>): string => displayUrl(statuses[c.id]?.url ?? c.url);

/** セットに入れ直せるもの。`column` があればそのコピー、なければ、カラムを閉じたプロファイル */
export type Reusable = { profile: Profile; column?: Column };

/**
 * `set` に入れられる、ほかのセットのカラムと、どのセットにもカラムのないプロファイル。
 * 閉じた `web` は開く URL が残っていないので入れない。決まりは `Model.kt` と同じ
 */
export function reusable({ sets, columns, profiles }: Workspace, set: SetId): Array<{ set: ColumnSet | null; items: Reusable[] }> {
  const others = sets.filter((s) => s.id !== set).map((s) => ({
    set: s,
    items: columns.filter((c) => c.set === s.id).flatMap((column) => profiles.filter((p) => p.id === column.profile).map((profile) => ({ profile, column }))),
  }));
  const closed = profiles.filter((p) => p.site !== "web" && !columns.some((c) => c.profile === p.id)).map((profile) => ({ profile }));
  return [...others, { set: null, items: closed }].filter((g) => g.items.length > 0);
}

const profileKey = (p: { site: SiteId; name: string }): string => `${p.site}:${p.name.toLowerCase()}`;

/** プロファイルを同期しているか */
export function isSynced({ sync }: Workspace, profile: { site: SiteId; name: string }): boolean {
  return sync.profiles.on && sync.items.some((i) => i.state === "on" && profileKey(i) === profileKey(profile));
}

/** スマホに伝えるものと同じ形。アイコンは、そのプロファイルのカラムで最後に選んだもの。決まりは `share.rs` と同じ */
export function sharedProfile({ columns }: Workspace, { id, site, name }: Profile): SharedProfile {
  const mine = columns.filter((c) => c.profile === id);
  const last = mine.filter((c) => c.icon !== undefined || c.icon_at !== undefined).reduce<Column | undefined>((a, c) => (a && (a.icon_at ?? 0) >= (c.icon_at ?? 0) ? a : c), undefined);
  return { site, name, url: mine.find((c) => c.home !== undefined)?.home, icon: last?.icon };
}

export type SyncRow = { profile: SharedProfile; on: boolean; onlyOnPhone: boolean };

/** 設定の画面で、同期するかを選べるプロファイル。`phone` は、前の同期でスマホにあったもの。どちらかで削除したものは出さない。決まりは `SharedProfiles.kt` と同じ */
export function syncRows(workspace: Workspace, phone: SharedProfile[]): SyncRow[] {
  const { profiles, sync } = workspace;
  const state = new Map(sync.items.map((i) => [profileKey(i), i.state]));
  const seen = new Set(profiles.map(profileKey));
  const others = phone.filter((p) => state.get(profileKey(p)) !== "deleted" && !seen.has(profileKey(p)) && seen.add(profileKey(p)));
  const row = (onlyOnPhone: boolean) => (profile: SharedProfile): SyncRow => ({ profile, on: state.get(profileKey(profile)) === "on", onlyOnPhone });
  return [...profiles.map((p) => row(false)(sharedProfile(workspace, p))), ...others.map(row(true))];
}

export function refreshLabel(secs: number | null): string | null {
  if (secs === null) return null;
  return secs % 60 === 0 ? tr(`${secs / 60} 分ごと`, `Every ${secs / 60} min`) : tr(`${secs} 秒ごと`, `Every ${secs} sec`);
}

/** 自動更新の間隔の選択肢 */
export const refreshOptions = (): Array<[number | null, string]> => [
  [null, tr("しない", "Off")],
  ...[1, 5, 15].map((n): [number, string] => [n * 60, tr(`${n} 分ごと`, `${n} min`)]),
];

export const columnCount = (n: number): string => tr(`${n} カラム`, plural(n, "column"));

/** カラムをたくさん更新しているときの注意。選ぶのは止めない */
export const refreshWarning = (): string => tr("短い間隔でたくさんのカラムを更新すると、アカウントが制限や凍結を受けることがあります。", "Refreshing many columns at short intervals can get your account limited or suspended.");

/** 自動更新で同じところに負担をかけるカラムをまとめる単位。URL を指定したカラムは、サイトがそれぞれ違うのでホスト名で分ける */
const refreshTarget = (c: Column): string => c.home ? new URL(c.home).hostname.replace(/^www\./, "") : c.site;

/** 1 分ごとか、一緒に動く同じサイトのカラムが 3 つ以上のとき。別のセットの自動更新だけのカラムは、止まっているので数えない。決まりは `Model.kt` と同じ */
export function refreshesOften(c: Column, all: Column[]): boolean {
  if (c.auto_refresh_secs === null) return false;
  return c.auto_refresh_secs <= 60 || all.filter((o) => refreshTarget(o) === refreshTarget(c) && o.auto_refresh_secs !== null && (o.set === c.set || o.notify)).length >= 3;
}

export function profileMono(name: string): string {
  return [...name.trim()][0] ?? "?";
}

export function columnLabel(c: Column, profileName: string): string {
  return `${c.site} ${profileName}`;
}

/** ホームの上のタブ（おすすめ、固定したリストなど）を変えても、URL が変わらないサイト */
const HOME_TABS: Partial<Record<SiteId, { home: RegExp; hint: () => string }>> = {
  x: { home: /^https:\/\/x\.com\/(home\/?)?$/, hint: () => tr("上のタブでリストを選んでからこのメニューを開くと、そのリストを指定できます", "To start on a list, pick it in the tabs at the top, then open this menu.") },
  bluesky: { home: /^https:\/\/bsky\.app\/?$/, hint: () => tr("ホーム上部で選んだタブは記憶できません。フィードやリストは、それぞれのページを開いてください", "The tab you pick at the top of Home can’t be remembered. To start on a feed or list, open its own page.") },
  misskey_io: { home: /^https:\/\/misskey\.io\/(timeline\/?)?$/, hint: () => tr("上のタブは、再読み込みすると、同じアカウントのほかのカラムで選んだタブに変わることがあります。リストやアンテナは、それぞれのページを開いてください", "After a reload, the tab at the top can switch to the one you last picked in another column with the same account. To start on a list or antenna, open its own page.") },
};

/** 最初に開くページを選ぶところに添える説明。`url` はいまのページ */
export function startPageHint(site: SiteId, url: string): string | null {
  const tabs = HOME_TABS[site];
  return tabs?.home.test(url.replace(/[?#].*$/, "")) ? tabs.hint() : null;
}

/** 新着を数えられないサイトの、通知の項目。`null` なら項目を出さない */
const NO_NOTIFY: Partial<Record<SiteId, () => string | null>> = { web: () => null, mixi2: () => tr("通知（mixi2 では使えません）", "Notifications (not available for mixi2)") };

/** 新着を数えられるサイトか */
export const countsNew = (site: SiteId): boolean => !(site in NO_NOTIFY);

/** 通知の項目に添える文字。`null` なら項目を出さない */
export const notifyLabel = (site: SiteId): string | null => (countsNew(site) ? tr("通知する", "Notify me") : (NO_NOTIFY[site]?.() ?? null));

/** いいねした投稿のメディアを保存する項目に添える文字。`null` なら、使えないので項目を出さない。サイトは `workspace/site.rs` の `saves_liked` と同じ */
export function saveLikedLabel(site: SiteId): string | null {
  switch (site) {
    case "x":
    case "bluesky": return tr("いいねした画像・動画を保存", "Save liked images and videos");
    case "pommu": return tr("いいねした画像を保存", "Save liked images");
    case "misskey_io": return tr("リアクションした画像・動画を保存", "Save images and videos I react to");
    case "chiact": return tr("リアクションした画像を保存", "Save images I react to");
    default: return null;
  }
}

/** 新着として、サイト自身が「通知」に付ける未読の数を使うか */
const COUNTS_OWN_UNREAD: readonly SiteId[] = ["x", "bluesky", "crepu", "misskey_io"];
const countsOwnUnread = (site: SiteId): boolean => COUNTS_OWN_UNREAD.includes(site);

/** 通知を選べるか。一覧の新しい投稿を数えるサイトは、自動更新がないと新着が分からない */
export const canNotify = (c: Column): boolean => countsNew(c.site) && (countsOwnUnread(c.site) || c.auto_refresh_secs !== null);

/** `taken` と重ならない名前。重なるときは番号を付ける */
export function freeName(base: string, taken: Array<{ name: string }>): string {
  const used = new Set(taken.map((p) => p.name.toLowerCase()));
  const head = base.slice(0, 60); // 名前は 64 文字まで（`apply.rs`）。番号の分を残す
  let name = head;
  for (let n = 2; used.has(name.toLowerCase()); n++) name = `${head} ${n}`;
  return name;
}

/** 新着の数のバッジ */
export function countBadge(site: SiteId, n: number): string {
  return countsOwnUnread(site) ? tr(`通知 ${n}`, `${n} unread`) : tr(`新着 ${n}`, `${n} new`);
}

/** 新着があるかを、読み上げで知らせる文 */
export function newsLabel(site: SiteId, unread: boolean): string {
  if (countsOwnUnread(site)) return unread ? tr("通知あり", "unread notifications") : tr("通知なし", "no unread notifications");
  return unread ? tr("新着あり", "new posts") : tr("新着なし", "no new posts");
}

/** 検索のページを URL で直接開けるサイト。値は `workspace/site.rs` の `search_prefix` */
export const canSearch = (site: SiteId): boolean => site !== "web";

/** `canSearch` のサイトの、検索のページか */
export const onSearchPage = (url: string): boolean => /^[^?#]*\/search(\/posts)?\?/.test(url);
