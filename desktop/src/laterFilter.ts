// 「あとで見る」の絞り込みと検索（architecture.md §4.12）。Android 版と同じ決まりで、`adapters/fixtures/later-view.json` で突き合わせる。
// `node --test` が型を外して読むので、型のほかは import しない

type Post = { site: string; name: string | null; account: string | null; text: string | null; tags: string[] };
type Tag = { id: string; name: string };

export type LaterQuery = {
  query: string;
  tags: string[];
  /** 選んだタグの「どれかを含む」。そうでなければ「すべて含む」 */
  any: boolean;
  untagged: boolean;
  site: string | null;
};

export const needleOf = (query: string): string => query.trim().toLowerCase();

export function filterPosts<P extends Post>(posts: P[], tags: Tag[], q: LaterQuery): P[] {
  const needle = needleOf(q.query);
  const names = new Map(tags.map((t) => [t.id, t.name]));
  return posts.filter((p) => {
    if (q.site && p.site !== q.site) return false;
    if (q.untagged && p.tags.length > 0) return false;
    const on = (id: string) => p.tags.includes(id);
    if (q.tags.length > 0 && !(q.any ? q.tags.some(on) : q.tags.every(on))) return false;
    if (!needle) return true;
    const fields = [p.name, p.account && `@${p.account}`, p.text, ...p.tags.map((id) => names.get(id))];
    return fields.some((f) => f?.toLowerCase().includes(needle));
  });
}

/** 検索に一致したところで区切る。奇数番目が一致した部分 */
export function splitMatches(text: string, query: string): string[] {
  const needle = needleOf(query);
  const lower = text.toLowerCase();
  // 小文字にすると長さが変わる文字があるときは、位置がずれるので区切らない
  if (!needle || lower.length !== text.length) return [text];
  const parts: string[] = [];
  let from = 0;
  for (let at = lower.indexOf(needle); at >= 0; at = lower.indexOf(needle, from)) {
    parts.push(text.slice(from, at), text.slice(at, at + needle.length));
    from = at + needle.length;
  }
  parts.push(text.slice(from));
  return parts;
}

/** タグの名前を、保存する形にする。Rust の `read_later/tags.rs` と同じ */
export const tagName = (input: string): string => [...input.replace(/\s+/g, " ").trim()].slice(0, 30).join("").trimEnd();

/** 一覧を開いたときの並びを保つ。消えたタグは除き、新しいタグは後ろに足す */
export function keepOrder(shown: string[], latest: string[]): string[] {
  const kept = shown.filter((id) => latest.includes(id));
  return [...kept, ...latest.filter((id) => !kept.includes(id))];
}
