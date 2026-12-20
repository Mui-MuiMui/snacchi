// Pommu の API の応答（と最初の描画に埋め込まれた Nuxt のデータ）から、投稿ごとの画像を覚える。
// 応答の形は Pommu が決めるので、型を信用せず値を一つずつ確かめる。
export interface StoredImage { mediaId: string; url: string; ext: string }
export interface StoredPost { postId: string; accountId: string; createdAt: string; images: StoredImage[] }

const POST_ID = /^[0-9a-f]{64}$/;
const IMAGE_URL = /^https:\/\/ch\.dlsite\.com\/pommu\/images\/([A-Za-z0-9-]{1,64})\.([A-Za-z0-9]{1,8})$/;
const MAX_DEPTH = 40;
const MAX_POSTS = 2000;

function isRecord(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

// 画面に出ている画像の URL（そのまま元のサイズ）→ 画像
export function imageFromUrl(raw: string): StoredImage | null {
  const m = IMAGE_URL.exec(raw);
  const mediaId = m?.[1];
  const ext = m?.[2];
  return mediaId && ext ? { mediaId, ext, url: raw } : null;
}

export const keyOf = (accountId: string, createdAt: string): string => `${accountId}|${createdAt}`;

// 任意の JSON から { user: { accountId }, post: { id, createdAt, imageUrls } } の組を探す
export function collectPosts(node: unknown, out: StoredPost[] = [], depth = 0): StoredPost[] {
  if (typeof node !== "object" || node === null || depth > MAX_DEPTH) return out;
  if (Array.isArray(node)) {
    for (const n of node) collectPosts(n, out, depth + 1);
    return out;
  }
  const rec = node as Record<string, unknown>;
  const { user, post } = rec;
  if (isRecord(user) && isRecord(post) && typeof post.id === "string" && POST_ID.test(post.id)) {
    const accountId = typeof user.accountId === "number" ? String(user.accountId) : null;
    if (accountId && /^\d+$/.test(accountId) && typeof post.createdAt === "string") {
      const list = Array.isArray(post.imageUrls) ? post.imageUrls : [];
      const images: StoredImage[] = [];
      for (const i of list) {
        const img = isRecord(i) && typeof i.url === "string" ? imageFromUrl(i.url) : null;
        if (img) images.push(img);
      }
      out.push({ postId: post.id, accountId, createdAt: post.createdAt, images });
    }
  }
  for (const k in rec) collectPosts(rec[k], out, depth + 1);
  return out;
}

const WRAPPERS = new Set(["ShallowReactive", "Reactive", "Ref", "ShallowRef"]);

// Nuxt が <script id="__NUXT_DATA__"> に入れる、重複を省いた配列（devalue 形式）を元の木に戻す
export function reviveNuxtData(data: unknown): unknown {
  if (!Array.isArray(data)) return null;
  const revive = (i: unknown, depth: number): unknown => {
    if (typeof i !== "number" || i < 0 || depth > MAX_DEPTH) return null;
    const v: unknown = data[i];
    if (Array.isArray(v)) {
      if (typeof v[0] === "string") return WRAPPERS.has(v[0]) ? revive(v[1], depth + 1) : null;
      return v.map((x) => revive(x, depth + 1));
    }
    if (isRecord(v)) {
      const o: Record<string, unknown> = {};
      for (const k in v) o[k] = revive(v[k], depth + 1);
      return o;
    }
    return v;
  };
  return revive(0, 0);
}

export class PostStore {
  private posts = new Map<string, StoredPost>();
  private byAuthorTime = new Map<string, string>();

  get(postId: string): StoredPost | undefined {
    return this.posts.get(postId);
  }

  // 投稿者と日時から探す（本文だけの投稿は画面に投稿 ID が出ないため）
  find(accountId: string, createdAt: string): StoredPost | undefined {
    const id = this.byAuthorTime.get(keyOf(accountId, createdAt));
    return id ? this.posts.get(id) : undefined;
  }

  get size(): number {
    return this.posts.size;
  }

  remember(list: StoredPost[]): void {
    for (const p of list) {
      this.posts.delete(p.postId); // 入れ直して新しい順に保つ
      this.posts.set(p.postId, p);
      this.byAuthorTime.set(keyOf(p.accountId, p.createdAt), p.postId);
      if (this.posts.size > MAX_POSTS) {
        const oldest = this.posts.keys().next().value as string;
        const o = this.posts.get(oldest);
        this.posts.delete(oldest);
        if (o) this.byAuthorTime.delete(keyOf(o.accountId, o.createdAt));
      }
    }
  }

  ingest(text: string): StoredPost[] {
    let data: unknown;
    try {
      data = JSON.parse(text);
    } catch {
      return [];
    }
    const list = collectPosts(data);
    this.remember(list);
    return list;
  }

  ingestNuxtScript(text: string): StoredPost[] {
    let data: unknown;
    try {
      data = JSON.parse(text);
    } catch {
      return [];
    }
    const list = collectPosts(reviveNuxtData(data));
    this.remember(list);
    return list;
  }
}
