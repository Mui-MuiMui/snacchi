// Threads がページに書き込んだデータと、GraphQL の応答から、投稿ごとの本文と、元の大きさのファイルを覚える。
// 応答の形は Threads が決めるので、型を信用せず値を一つずつ確かめる。
import { nameOf } from "../common/post-text";

export interface StoredMedia {
  kind: "image" | "video";
  mediaId: string;
  url: string;
  thumb: string;
  ext: string;
}

export interface StoredPost {
  code: string; // 投稿 URL の終わりの部分
  username: string;
  name: string | null;
  text: string;
  media: StoredMedia[];
}

const CODE = /^[A-Za-z0-9_-]{1,64}$/;
export const USERNAME = /^[A-Za-z0-9_]+(?:\.[A-Za-z0-9_]+)*$/;
const MEDIA_HOST = /\.(?:cdninstagram\.com|fbcdn\.net)$/; // アプリの側の許可リスト（site.rs、Model.kt）と同じ
const THUMB_WIDTH = 320;
const MAX_DEPTH = 80;
const MAX_POSTS = 2000;

type Rec = Record<string, unknown>;
const isRecord = (v: unknown): v is Rec => typeof v === "object" && v !== null && !Array.isArray(v);
const list = (v: unknown): Rec[] => (Array.isArray(v) ? v.filter(isRecord) : []);
const str = (v: unknown): string => (typeof v === "string" ? v : "");

// 同じ画像でも、大きさや配る場所で URL が変わる。変わらないのはファイル名だけ
export function fileOf(src: string | null | undefined): { id: string; url: string; ext: string } | null {
  try {
    const url = new URL(src ?? "");
    const name = /\/([A-Za-z0-9_-]+)\.([a-z0-9]+)$/i.exec(url.pathname);
    if (url.protocol !== "https:" || !MEDIA_HOST.test(url.host) || !name?.[1] || !name[2]) return null;
    const ext = (/(?:^|_)dst-([a-z]+)/.exec(url.searchParams.get("stp") ?? "")?.[1] ?? name[2]).toLowerCase();
    return { id: name[1], url: url.href, ext: ["png", "webp", "gif", "avif", "mp4"].includes(ext) ? ext : "jpg" };
  } catch {
    return null;
  }
}

// carousel_media があれば、投稿そのものの画像は 1 枚目と同じ
function mediaOf(r: Rec): StoredMedia[] {
  const parts = list(r.carousel_media);
  return (parts.length > 0 ? parts : [r]).flatMap((m): StoredMedia[] => {
    const sizes = list(isRecord(m.image_versions2) ? m.image_versions2.candidates : null).filter((c) => fileOf(str(c.url)));
    const width = (c: Rec): number => (typeof c.width === "number" ? c.width : 0);
    const [largest, ...rest] = [...sizes].sort((a, b) => width(b) - width(a));
    const image = fileOf(str(largest?.url));
    if (!image) return [];
    const thumb = fileOf(str(rest.filter((c) => width(c) >= THUMB_WIDTH).at(-1)?.url))?.url ?? image.url;
    const videos = list(m.video_versions);
    if (videos.length === 0) return [{ kind: "image", mediaId: image.id, url: image.url, thumb, ext: image.ext }];
    // 動画の URL のファイル名は長く、画質ごとに違うことがあるので、表紙の名前で見分ける
    const movie = fileOf(str(videos.sort((a, b) => width(b) - width(a))[0]?.url));
    return movie?.ext === "mp4" ? [{ kind: "video", mediaId: image.id, url: movie.url, thumb, ext: "mp4" }] : [];
  });
}

export class PostStore {
  unread: number | null = null; // 未読の通知の数。まだ届いていなければ null
  private readonly posts = new Map<string, StoredPost>();

  get(code: string): StoredPost | undefined {
    return this.posts.get(code);
  }

  ingest(text: string): void {
    // 応答は、1 行に 1 つずつの JSON のことがある
    for (const line of text.split("\n")) {
      if (!line.trim()) continue;
      try {
        this.collect(JSON.parse(line), 0);
      } catch {
        continue;
      }
    }
  }

  private collect(node: unknown, depth: number): void {
    if (typeof node !== "object" || node === null || depth > MAX_DEPTH) return;
    if (isRecord(node)) this.take(node);
    for (const v of Object.values(node)) this.collect(v, depth + 1);
  }

  private take(r: Rec): void {
    const badge = r.xdt_text_app_notification_badge;
    if (isRecord(badge) && Number.isSafeInteger(badge.total_count) && (badge.total_count as number) >= 0) this.unread = badge.total_count as number;
    const code = str(r.code);
    const username = isRecord(r.user) ? str(r.user.username) : "";
    if (!CODE.test(code) || !USERNAME.test(username) || !("caption" in r) || !("image_versions2" in r)) return;
    const text = isRecord(r.caption) ? str(r.caption.text).trim() : "";
    this.posts.delete(code); // 入れ直して新しい順に保つ
    this.posts.set(code, { code, username, name: nameOf(str((r.user as Rec).full_name)), text, media: mediaOf(r) });
    if (this.posts.size > MAX_POSTS) this.posts.delete(this.posts.keys().next().value as string);
  }
}
