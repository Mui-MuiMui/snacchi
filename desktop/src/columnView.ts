import type { Column } from "./bindings/Column";
import type { ColumnStatus } from "./bindings/ColumnStatus";

/** カラム本体に何を出すか。`failed` は Rust が失敗を知らせる手段ができたら使う（今の `ColumnStatus` には無い） */
export type ColumnKind = "live" | "loading" | "suspended" | "discarded" | "login" | "failed";

const LOGIN_PATH = /\/(login|signin|sign_in|i\/flow\/login)(\/|$|\?)/i;

export function columnKind(status: ColumnStatus | undefined, failed = false): ColumnKind {
  if (failed) return "failed";
  if (!status) return "loading";
  if (status.lifecycle === "discarded") return "discarded";
  if (status.lifecycle === "suspended") return "suspended";
  if (isLoginUrl(status.url)) return "login";
  return status.loading ? "loading" : "live";
}

function isLoginUrl(url: string): boolean {
  try {
    return LOGIN_PATH.test(new URL(url).pathname + "/");
  } catch {
    return false;
  }
}

export function displayUrl(url: string): string {
  return url.replace(/^https?:\/\//, "").replace(/\/$/, "");
}

export function refreshLabel(secs: number | null): string | null {
  if (secs === null) return null;
  return secs % 60 === 0 ? `${secs / 60} 分ごと` : `${secs} 秒ごと`;
}

export function profileMono(name: string): string {
  return [...name.trim()][0] ?? "?";
}

export function columnLabel(c: Column, profileName: string): string {
  return `${c.site} ${profileName}`;
}
