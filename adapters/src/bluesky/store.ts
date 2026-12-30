// Bluesky の API（/xrpc/app.bsky.*）の応答から、投稿ごとの本文と、元のファイルを覚える。
// 応答の形は Bluesky が決めるので、型を信用せず値を一つずつ確かめる。
import { nameOf } from "../common/post-text";

export interface StoredMedia {
  kind: "image" | "video";
  mediaId: string; // ファイルの CID
  url: string;
  ext: string;
  fallbackUrl?: string;
}

export interface StoredPost {
  rkey: string; // 投稿 URL の終わりの部分
  did: string; // 投稿者の変わらない ID
  handle: string | null; // 「@」の後ろの名前。使えなくなっていれば null
  name: string | null; // 表示名
  text: string;
  media: StoredMedia[];
}

const DID = "did:[a-z]+:[A-Za-z0-9._:%-]+";
const POST_URI = new RegExp(`^at://(${DID})/app\\.bsky\\.feed\\.post/([A-Za-z0-9_-]{1,128})$`);
const CDN_IMAGE = new RegExp(`^https://cdn\\.bsky\\.app/img/feed_(?:thumbnail|fullsize)/plain/(${DID})/([a-z0-9]{1,128})(?:@[a-z]+)?$`);
const CID = /^[a-z0-9]{1,128}$/;
// 使えなくなった名前は handle.invalid になる
const HANDLE = /^(?!handle\.invalid$)(?=.{1,253}$)[a-z0-9-]+(?:\.[a-z0-9-]+)+$/i;
const MAX_DEPTH = 60;
const MAX_POSTS = 2000;

type Rec = Record<string, unknown>;
const isRecord = (v: unknown): v is Rec => typeof v === "object" && v !== null && !Array.isArray(v);
const list = (v: unknown): Rec[] => (Array.isArray(v) ? v.filter(isRecord) : []);

export const asHandle = (v: unknown): string | null => (typeof v === "string" && HANDLE.test(v) ? v : null);

// 投稿されたファイルそのもの。Bluesky の外に自分のデータを置いている人の分は、ここからは取れない
const original = (did: string, cid: string): string => `https://bsky.social/xrpc/com.atproto.sync.getBlob?did=${did}&cid=${cid}`;

// 表示用に作り直された画像。縦横は元のままだが、粗くなる。だれの分でも取れる
const resized = (did: string, cid: string, format: string): string => `https://cdn.bsky.app/img/feed_fullsize/plain/${did}/${cid}@${format}`;

const EXT: Record<string, string> = { "image/jpeg": "jpg", "image/png": "png", "image/webp": "webp" };

// 画面に出ている投稿の画像。アイコンなど、投稿の画像でないものは null
export function imageFromUrl(src: string | null | undefined): StoredMedia | null {
  const m = CDN_IMAGE.exec(src ?? "");
  return m?.[1] && m[2] ? { kind: "image", mediaId: m[2], url: resized(m[1], m[2], "jpeg"), ext: "jpg" } : null;
}

function blobOf(v: unknown): { cid: string; mime: string } | null {
  const cid = isRecord(v) ? (isRecord(v.ref) ? v.ref.$link : v.cid) : null; // cid は、昔の投稿の形
  return isRecord(v) && typeof cid === "string" && CID.test(cid) ? { cid, mime: String(v.mimeType) } : null;
}

// images：4 枚まで。gallery：それより多いとき。引用と一緒のときは media の中に入る
function mediaOf(did: string, embed: unknown): StoredMedia[] {
  if (!isRecord(embed)) return [];
  if (isRecord(embed.media)) return mediaOf(did, embed.media);
  const movie = blobOf(embed.video);
  // 再生用の HLS ではなく、元の mp4（音声入り）
  if (movie) return movie.mime === "video/mp4" ? [{ kind: "video", mediaId: movie.cid, url: original(did, movie.cid), ext: "mp4" }] : [];
  return [...list(embed.images), ...list(embed.items)].flatMap((i) => {
    const b = blobOf(i.image);
    if (!b) return [];
    const ext = EXT[b.mime];
    // 元の形式が分からなければ、JPEG に作り直されたものにする
    if (!ext) return [{ kind: "image", mediaId: b.cid, url: resized(did, b.cid, "jpeg"), ext: "jpg" }];
    return [{ kind: "image", mediaId: b.cid, url: original(did, b.cid), ext, fallbackUrl: resized(did, b.cid, b.mime.slice("image/".length)) }];
  });
}

// 長いリンクは「example.com/abc...」と短くして投稿される。facets にある元の URL に戻す。位置は UTF-8 のバイト数
function fullText(record: Rec): string {
  const text = typeof record.text === "string" ? record.text : "";
  const bytes = new TextEncoder().encode(text);
  const decode = (from: number, to?: number): string => new TextDecoder().decode(bytes.slice(from, to));
  let out = "";
  let at = 0;
  const links = list(record.facets).flatMap((f) => {
    const { byteStart: from, byteEnd: to } = isRecord(f.index) ? f.index : {};
    const uri = list(f.features).find((x) => typeof x.uri === "string")?.uri;
    return typeof from === "number" && typeof to === "number" && typeof uri === "string" ? [{ from, to, uri }] : [];
  });
  for (const { from, to, uri } of links.sort((a, b) => a.from - b.from)) {
    const shown = /^(.+?)(?:\.{3}|…)$/.exec(decode(from, to))?.[1];
    if (from < at || !shown || !uri.replace(/^https?:\/\//, "").startsWith(shown.replace(/^https?:\/\//, ""))) continue;
    out += decode(at, from) + uri;
    at = to;
  }
  return (out + decode(at)).trim();
}

export class PostStore {
  private posts = new Map<string, StoredPost>();
  private byName = new Map<string, string>(); // 名前と rkey から
  private byMedia = new Map<string, string>(); // 画像を大きく開くと、投稿へのリンクが画面にない

  // author：投稿の URL に入っている、名前か DID
  get(author: string, rkey: string): StoredPost | undefined {
    const key = `${author}/${rkey}`;
    return this.posts.get(this.byName.get(key.toLowerCase()) ?? key);
  }

  withMedia(mediaId: string): StoredPost | undefined {
    return this.posts.get(this.byMedia.get(mediaId) ?? "");
  }

  ingest(text: string): void {
    let data: unknown;
    try {
      data = JSON.parse(text);
    } catch {
      return;
    }
    this.collect(data, 0);
  }

  private collect(node: unknown, depth: number): void {
    if (typeof node !== "object" || node === null || depth > MAX_DEPTH) return;
    if (isRecord(node)) this.take(node);
    for (const v of Object.values(node)) this.collect(v, depth + 1);
  }

  // 投稿は record、引用された投稿は value に中身がある
  private take(r: Rec): void {
    const m = typeof r.uri === "string" ? POST_URI.exec(r.uri) : null;
    const record = isRecord(r.record) ? r.record : r.value;
    if (!m?.[1] || !m[2] || !isRecord(r.author) || !isRecord(record)) return;
    const [, did, rkey] = m;
    const handle = asHandle(r.author.handle);
    const post: StoredPost = { rkey, did, handle, name: nameOf(typeof r.author.displayName === "string" ? r.author.displayName : null), text: fullText(record), media: mediaOf(did, record.embed) };
    const key = `${did}/${rkey}`;
    this.posts.delete(key); // 入れ直して新しい順に保つ
    this.posts.set(key, post);
    if (handle) this.byName.set(`${handle}/${rkey}`.toLowerCase(), key);
    for (const x of post.media) this.byMedia.set(x.mediaId, key);
    if (this.posts.size > MAX_POSTS) this.forget(this.posts.keys().next().value as string);
  }

  private forget(key: string): void {
    const old = this.posts.get(key);
    this.posts.delete(key);
    if (old?.handle) this.byName.delete(`${old.handle}/${old.rkey}`.toLowerCase());
    for (const x of old?.media ?? []) if (this.byMedia.get(x.mediaId) === key) this.byMedia.delete(x.mediaId);
  }
}
