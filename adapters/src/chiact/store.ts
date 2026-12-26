// Chiact のページが受け取ったデータから、画面に出ていないものを覚える。
// - 投稿者の ID（user_name / userName）
// - 本文（caption）
// - 元のサイズの画像の URL（投稿ページのデータだけにある）
// 応答の形は Chiact が決めるので、型を信用せず値を一つずつ確かめる。
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const ACCOUNT = /^[A-Za-z0-9_-]{1,64}$/; // アプリが受け付ける形（adapter_bridge）
const ORIGINAL = /^\/posts\/\d+\/media\/(\d+)\/original\/[^/]+$/;
const CDN = "cdn.private.chiact.net";
const MAX_DEPTH = 60;
const MAX_ENTRIES = 2000;

type Rec = Record<string, unknown>;
const isRecord = (v: unknown): v is Rec => typeof v === "object" && v !== null && !Array.isArray(v);

function put(map: Map<string, string>, key: string, value: string): void {
  map.delete(key); // 入れ直して新しい順に保つ
  map.set(key, value);
  if (map.size > MAX_ENTRIES) map.delete(map.keys().next().value as string);
}

export class PostStore {
  private accounts = new Map<string, string>();
  private captions = new Map<string, string>();
  private originals = new Map<string, string>();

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
    if (typeof r.srcoriginal !== "string") return;
    try {
      const u = new URL(r.srcoriginal);
      const id = u.protocol === "https:" && u.hostname === CDN ? ORIGINAL.exec(u.pathname)?.[1] : undefined;
      if (id) put(this.originals, id, u.href);
    } catch {
      return;
    }
  }

  private remember(uuid: unknown, account: unknown): void {
    if (typeof uuid === "string" && UUID.test(uuid) && typeof account === "string" && ACCOUNT.test(account)) {
      put(this.accounts, uuid.toLowerCase(), account);
    }
  }
}

function parse(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}
