// Chiact のページが受け取ったデータから、画面に出ていないものを覚える。
// - 投稿者の ID（user_name / userName）
// - 本文（caption）
// - 元のサイズの画像の URL（投稿ページのデータだけにある）
// - 投稿のすべての画像（medias。投稿ページでは images）
// 応答の形は Chiact が決めるので、型を信用せず値を一つずつ確かめる。
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const ACCOUNT = /^[A-Za-z0-9_-]{1,64}$/; // アプリが受け付ける形（adapter_bridge）
const MEDIA = /^\/posts\/\d+\/media\/(\d+)\/([^/]+)\/[^/]+$/;
const CDN = "cdn.private.chiact.net";
const MAX_DEPTH = 60;
const MAX_ENTRIES = 2000;

type Rec = Record<string, unknown>;
const isRecord = (v: unknown): v is Rec => typeof v === "object" && v !== null && !Array.isArray(v);

export interface StoredImage { mediaId: string; url: string }

function put<T>(map: Map<string, T>, key: string, value: T): void {
  map.delete(key); // 入れ直して新しい順に保つ
  map.set(key, value);
  if (map.size > MAX_ENTRIES) map.delete(map.keys().next().value as string);
}

export class PostStore {
  private accounts = new Map<string, string>();
  private captions = new Map<string, string>();
  private originals = new Map<string, string>();
  private posts = new Map<string, StoredImage[]>();

  // 投稿の順に並んだ、すべての画像
  images(uuid: string): StoredImage[] | undefined {
    return this.posts.get(uuid);
  }

  caption(uuid: string): string | undefined {
    return this.captions.get(uuid);
  }

  account(uuid: string): string | undefined {
    return this.accounts.get(uuid);
  }

  original(mediaId: string): string | undefined {
    return this.originals.get(mediaId);
  }

  // JSON、または Next.js の行ごとのデータ（「番号:JSON」が並ぶ）
  ingest(text: string): void {
    const whole = parse(text);
    if (whole !== undefined) return this.collect(whole, 0);
    for (const line of text.split("\n")) {
      const at = line.indexOf(":");
      if (at > 0) this.collect(parse(line.slice(at + 1)), 0);
    }
  }

  private collect(node: unknown, depth: number): void {
    if (typeof node !== "object" || node === null || depth > MAX_DEPTH) return;
    if (isRecord(node)) this.take(node);
    for (const v of Object.values(node)) this.collect(v, depth + 1);
  }

  private take(r: Rec): void {
    this.remember(r.uuid, isRecord(r.user) ? r.user.user_name : null); // API の応答
    this.remember(r.postUuid, isRecord(r.author) ? r.author.userName : null); // 投稿ページの埋め込み
    const uuid = r.uuid ?? r.postUuid;
    if (typeof uuid === "string" && UUID.test(uuid) && typeof r.caption === "string" && r.caption.trim()) {
      put(this.captions, uuid.toLowerCase(), r.caption.trim());
    }
    if (typeof uuid === "string" && UUID.test(uuid)) {
      const images = [r.medias, r.images].flatMap((list) => (Array.isArray(list) ? list.filter(isRecord).flatMap((m) => imageOf(m.srcoriginal ?? m.url) ?? []) : []));
      if (images.length > 0) put(this.posts, uuid.toLowerCase(), images);
    }
    for (const url of [r.srcoriginal, r.url]) {
      const image = imageOf(url);
      if (image?.kind === "original") put(this.originals, image.mediaId, image.url);
    }
  }

  private remember(uuid: unknown, account: unknown): void {
    if (typeof uuid === "string" && UUID.test(uuid) && typeof account === "string" && ACCOUNT.test(account)) {
      put(this.accounts, uuid.toLowerCase(), account);
    }
  }
}

// 画像の CDN の URL でなければ null（動画の投稿があっても、画像だけを覚える）
function imageOf(raw: unknown): (StoredImage & { kind: string }) | null {
  if (typeof raw !== "string") return null;
  try {
    const u = new URL(raw);
    const [, mediaId, kind] = (u.protocol === "https:" && u.hostname === CDN && MEDIA.exec(u.pathname)) || [];
    return mediaId && kind ? { mediaId, kind, url: u.href } : null;
  } catch {
    return null;
  }
}

function parse(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}
