import type { Column } from "./bindings/Column";
import type { ColumnStatus } from "./bindings/ColumnStatus";
import type { SiteId } from "./bindings/SiteId";

/** カラム本体に何を出すか。`failed` は開発用のギャラリーで失敗の表示を見せるときに使う（本物は `load_error`） */
export type ColumnKind = "live" | "loading" | "suspended" | "discarded" | "login" | "failed";

const LOGIN_PATH = /\/(login|signin|sign_in|i\/flow\/login)(\/|$|\?)/i;

export function columnKind(status: ColumnStatus | undefined, failed = false): ColumnKind {
  if (failed || status?.load_error) return "failed";
  if (!status) return "loading";
  if (status.lifecycle === "discarded") return "discarded";
  if (status.lifecycle === "suspended") return "suspended";
  if (isLoggedOut(status)) return "login";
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

/** 通知を選べるか。X 以外は自分では一覧を更新しないので、自動更新がないと新着が分からない */
export const canNotify = (c: Column): boolean => c.site === "x" || c.auto_refresh_secs !== null;

/** 数えているもの。X は、X の「通知」に付く数字をそのまま使う */
export const countLabel = (site: SiteId): string => (site === "x" ? "通知" : "新着");
