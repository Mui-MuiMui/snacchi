// Misskey の応答から、ノートごとの本文と、添付されたファイルを覚える。
// 応答の形は Misskey が決めるので、型を信用せず値を一つずつ確かめる。
import { nameOf } from "../common/post-text";

export interface NoteFile {
  kind: "image" | "video";
  mediaId: string;
  url: string; // サイトが大きく表示するときのもの
  thumb: string | null; // 一覧に出るもの
  ext: string;
  sensitive: boolean;
}

export interface Note {
  id: string;
  account: string;
  name: string | null;
  text: string;
  files: NoteFile[];
}

const ID = /^[A-Za-z0-9]{1,64}$/;
const MAX_DEPTH = 60;
const MAX_NOTES = 2000;
const EXT: Record<string, string> = { "image/jpeg": "jpg", "image/png": "png", "image/apng": "png", "image/webp": "webp", "image/gif": "gif", "image/avif": "avif" };
const EXT_IN_URL: Record<string, string> = { jpg: "jpg", jpeg: "jpg", png: "png", webp: "webp", gif: "gif", avif: "avif" };

type Rec = Record<string, unknown>;
const isRecord = (v: unknown): v is Rec => typeof v === "object" && v !== null && !Array.isArray(v);
const str = (v: unknown): string => (typeof v === "string" ? v : "");

// ファイル名に使えない文字は _ にする。ほかのサーバーのユーザー名には . が入ることがある
export const asAccount = (username: string): string => username.replace(/[^A-Za-z0-9_-]/g, "_") || "unknown";

export class NoteStore {
  private readonly notes = new Map<string, Note>();
  private readonly byFile = new Map<string, string>(); // 画像を大きく開くと、ノートへのリンクが画面にない

  constructor(private readonly mediaHosts: string[]) {}

  get(id: string): Note | undefined {
    return this.notes.get(id);
  }

  // src: 画面に出ている画像か動画の URL
  withFile(src: string): Note | undefined {
    return this.notes.get(this.byFile.get(src) ?? "");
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

  private take(r: Rec): void {
    const id = str(r.id);
    if (!ID.test(id) || !isRecord(r.user) || typeof r.user.username !== "string" || !("text" in r) || !("visibility" in r)) return;
    const files = Array.isArray(r.files) ? r.files.flatMap((f) => this.fileOf(f) ?? []) : [];
    const text = [str(r.cw), str(r.text)].filter(Boolean).join("\n").trim();
    this.notes.delete(id); // 入れ直して新しい順に保つ
    this.notes.set(id, { id, account: asAccount(r.user.username), name: nameOf(str(r.user.name)), text, files });
    for (const src of files.flatMap(srcsOf)) this.byFile.set(src, id);
    if (this.notes.size > MAX_NOTES) this.forget(this.notes.keys().next().value as string);
  }

  private forget(id: string): void {
    const old = this.notes.get(id);
    this.notes.delete(id);
    for (const src of old?.files.flatMap(srcsOf) ?? []) if (this.byFile.get(src) === id) this.byFile.delete(src);
  }

  private fileOf(f: unknown): NoteFile | null {
    if (!isRecord(f) || !ID.test(str(f.id))) return null;
    const url = this.allowed(f.url);
    const type = str(f.type);
    // 表示用に作り直された画像は、もとと形式が違うことがある。URL に書かれているほうを使う
    const inUrl = EXT_IN_URL[/\.([a-z]+)$/i.exec(url?.pathname ?? "")?.[1]?.toLowerCase() ?? ""];
    const ext = type === "video/mp4" ? "mp4" : EXT[type] && (inUrl ?? EXT[type]);
    if (!url || !ext) return null;
    return { kind: ext === "mp4" ? "video" : "image", mediaId: str(f.id), url: url.href, thumb: this.allowed(f.thumbnailUrl)?.href ?? null, ext, sensitive: f.isSensitive === true };
  }

  private allowed(v: unknown): URL | null {
    try {
      const url = new URL(str(v));
      return url.protocol === "https:" && this.mediaHosts.includes(url.host) ? url : null;
    } catch {
      return null;
    }
  }
}

export const srcsOf = (f: NoteFile): string[] => (f.thumb ? [f.url, f.thumb] : [f.url]);
