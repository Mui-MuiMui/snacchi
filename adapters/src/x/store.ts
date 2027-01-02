// X の API の応答から投稿ごとのメディアと本文を覚える。応答の形は X が決めるので、型を信用せず値を一つずつ確かめる。
export type StoredMedia =
  | { kind: "image"; mediaId: string; url: string; ext: string }
  | { kind: "video"; mediaId: string | null; url: string };

export const ACCOUNT = /^[A-Za-z0-9_]{1,50}$/;
export interface PostId { postId: string; account: string }

const SAFE_ID = /^[A-Za-z0-9_-]+$/;
const MAX_DEPTH = 40;
const MAX_POSTS = 2000;

function isRecord(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

function bitrateOf(v: Record<string, unknown>): number {
  return typeof v.bitrate === "number" ? v.bitrate : 0;
}

// 映像と音声が入った mp4 のうち、いちばんビットレートが高いもの
function bestMp4(variants: unknown): string | null {
  if (!Array.isArray(variants)) return null;
  let best: { url: string; bitrate: number } | null = null;
  for (const v of variants) {
    if (!isRecord(v) || v.content_type !== "video/mp4" || typeof v.url !== "string") continue;
    const bitrate = bitrateOf(v);
    if (!best || bitrate > best.bitrate) best = { url: v.url, bitrate };
  }
  return best?.url ?? null;
}

// https://pbs.twimg.com/media/<id>.<ext> → 元のサイズの URL
export function photoFromUrl(raw: string): Extract<StoredMedia, { kind: "image" }> | null {
  let u: URL;
  try {
    u = new URL(raw, "https://pbs.twimg.com");
  } catch {
    return null;
  }
  const m = /^\/media\/([A-Za-z0-9_-]+)(?:\.([A-Za-z0-9]+))?$/.exec(u.pathname);
  const mediaId = m?.[1];
  if (u.hostname !== "pbs.twimg.com" || !mediaId) return null;
  const ext = m?.[2] ?? u.searchParams.get("format") ?? "jpg";
  if (!/^[A-Za-z0-9]+$/.test(ext)) return null;
  return { kind: "image", mediaId, ext, url: `https://pbs.twimg.com/media/${mediaId}?format=${ext}&name=orig` };
}

function mediaOf(m: unknown): StoredMedia | null {
  if (!isRecord(m)) return null;
  if (isRecord(m.video_info)) {
    const url = bestMp4(m.video_info.variants);
    if (!url) return null;
    const key = typeof m.media_key === "string" && SAFE_ID.test(m.media_key) ? m.media_key : null;
    return { kind: "video", mediaId: key, url };
  }
  if (m.type === "photo" && typeof m.media_url_https === "string") return photoFromUrl(m.media_url_https);
  return null;
}

const records = (v: unknown): Record<string, unknown>[] => (Array.isArray(v) ? v.filter(isRecord) : []);

// 投稿の本文。画面と同じように、t.co は元の URL に直し、返信先の @ と、画像や引用の URL は省く
function textOf(rec: Record<string, unknown>, legacy: Record<string, unknown>): string | null {
  const note = isRecord(rec.note_tweet) && isRecord(rec.note_tweet.note_tweet_results) ? rec.note_tweet.note_tweet_results.result : null;
  const long = isRecord(note) && typeof note.text === "string" ? note : null; // 長い投稿の全文
  const whole = long ? long.text : legacy.full_text;
  if (typeof whole !== "string") return null;
  const range: unknown = legacy.display_text_range;
  const from = !long && Array.isArray(range) && typeof range[0] === "number" ? range[0] : 0;
  let text = Array.from(whole).slice(from).join("");

  const entities = isRecord(legacy.entities) ? legacy.entities : {};
  const quoted = isRecord(legacy.quoted_status_permalink) ? [legacy.quoted_status_permalink] : [];
  for (const { url } of [...records(entities.media), ...quoted]) {
    if (typeof url === "string" && url && text.trimEnd().endsWith(url)) text = text.trimEnd().slice(0, -url.length);
  }
  const links = long ? (isRecord(long.entity_set) ? long.entity_set.urls : null) : entities.urls;
  for (const { url, expanded_url: full } of records(links)) {
    if (typeof url === "string" && url && typeof full === "string") text = text.replaceAll(url, full);
  }
  return text.replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&amp;", "&").trim() || null;
}

function authorOf(post: Record<string, unknown>): string | null {
  const users = isRecord(post.core) && isRecord(post.core.user_results) ? post.core.user_results.result : null;
  if (!isRecord(users)) return null;
  for (const u of [users.core, users.legacy]) {
    if (isRecord(u) && typeof u.screen_name === "string" && ACCOUNT.test(u.screen_name)) return u.screen_name;
  }
  return null;
}

// リポストなら、元の投稿の番号と投稿者
function originalOf(legacy: Record<string, unknown>): PostId | null {
  const found = isRecord(legacy.retweeted_status_result) ? legacy.retweeted_status_result.result : null;
  const post = isRecord(found) && isRecord(found.tweet) ? found.tweet : found; // 表示に制限のある投稿は、もう 1 段深い
  if (!isRecord(post) || typeof post.rest_id !== "string" || !/^\d+$/.test(post.rest_id)) return null;
  const account = authorOf(post);
  return account ? { postId: post.rest_id, account } : null;
}

// 広告の画像や動画は、投稿のメディアではなく、カードの中の JSON に入っていることがある
function cardMedia(card: unknown): unknown[] {
  const values = isRecord(card) && isRecord(card.legacy) ? records(card.legacy.binding_values) : [];
  const unified = values.find((v) => v.key === "unified_card")?.value;
  if (!isRecord(unified) || typeof unified.string_value !== "string") return [];
  try {
    const data: unknown = JSON.parse(unified.string_value);
    return isRecord(data) && isRecord(data.media_entities) ? Object.values(data.media_entities) : [];
  } catch {
    return [];
  }
}

// 画像の URL から、大きさや拡張子によらない部分を取り出す。アイコンは投稿の見分けに使えない
export function imageKeys(text: string): string[] {
  return Array.from(text.matchAll(/pbs\.twimg\.com\/([\w/-]+)/g), (m) => m[1] as string).filter((k) => !k.startsWith("profile_images/"));
}

// 空白と、絵文字に付く見えない文字の違いは気にしない
const squash = (text: string): string => text.replace(/[\s\u200B\uFE0E\uFE0F]/gu, "");

interface Look { account: string; images: Set<string> }

function put<T>(map: Map<string, T>, key: string, value: T): void {
  map.delete(key); // 入れ直して新しい順に保つ
  map.set(key, value);
  if (map.size > MAX_POSTS) map.delete(map.keys().next().value as string);
}

export class PostStore {
  private posts = new Map<string, StoredMedia[]>();
  private texts = new Map<string, string>();
  private originals = new Map<string, PostId>();
  private looks = new Map<string, Look>();

  original(repostId: string): PostId | undefined {
    return this.originals.get(repostId);
  }

  text(postId: string): string | undefined {
    return this.texts.get(postId);
  }

  // 画面に投稿の番号が書かれていないとき（広告）に、投稿者・本文・画像から投稿を探す。決めきれなければ null
  find(account: string, shownText: string | null, shownImages: string[]): PostId | null {
    const shown = shownText && squash(shownText);
    const same = Array.from(this.looks)
      .filter(([id, look]) => look.account.toLowerCase() === account.toLowerCase() && (!shown || squash(this.texts.get(id) ?? "").startsWith(shown)))
      .reverse(); // 新しく届いた順
    const byImage = same.find(([, look]) => shownImages.some((i) => look.images.has(i)));
    const found = byImage ?? (shown && same.length === 1 ? same[0] : undefined);
    return found ? { postId: found[0], account: found[1].account } : null;
  }

  get(postId: string): StoredMedia[] | undefined {
    return this.posts.get(postId);
  }

  get size(): number {
    return this.posts.size;
  }

  // 応答の本文（JSON）を取り込む。JSON でなければ何もしない
  ingest(text: string): void {
    let data: unknown;
    try {
      data = JSON.parse(text);
    } catch {
      return;
    }
    this.walk(data, 0);
  }

  private walk(node: unknown, depth: number): void {
    if (typeof node !== "object" || node === null || depth > MAX_DEPTH) return;
    if (Array.isArray(node)) {
      for (const n of node) this.walk(n, depth + 1);
      return;
    }
    const rec = node as Record<string, unknown>;
    if (typeof rec.rest_id === "string" && /^\d+$/.test(rec.rest_id) && isRecord(rec.legacy)) {
      this.remember(rec.rest_id, rec.legacy, rec.card);
      const account = authorOf(rec);
      if (account && !rec.legacy.retweeted_status_result) {
        const images = imageKeys(JSON.stringify([rec.legacy.extended_entities, rec.legacy.entities, rec.card]).replaceAll("\\", ""));
        put(this.looks, rec.rest_id, { account, images: new Set(images) });
      }
      const original = originalOf(rec.legacy);
      if (original) put(this.originals, rec.rest_id, original);
      // リポスト自身の本文は「RT @…」で始まり、途中で切れている
      const text = rec.legacy.retweeted_status_result ? null : textOf(rec, rec.legacy);
      if (text) put(this.texts, rec.rest_id, text);
    }
    for (const k in rec) this.walk(rec[k], depth + 1);
  }

  private remember(postId: string, legacy: Record<string, unknown>, card: unknown): void {
    const entities = isRecord(legacy.extended_entities) ? legacy.extended_entities : legacy.entities;
    const list = isRecord(entities) && Array.isArray(entities.media) ? entities.media : [];
    const media: StoredMedia[] = [];
    for (const m of [...list, ...cardMedia(card)]) {
      const s = mediaOf(m);
      if (s) media.push(s);
    }
    if (media.length > 0) put(this.posts, postId, media);
  }
}
