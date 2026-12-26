import type { Lang } from "./bindings/Lang";
import type { Language } from "./bindings/Language";

let os: Lang = "ja";
let now: Lang = "ja";

/** OS の言語。Rust に合わせる（`lang.rs`）。最初に描く前に呼ぶ */
export function setOsLang(lang: Lang): void {
  os = lang;
}

/** 設定の言語に切り替える。`tr` は描くたびに読むので、このあとに描き直せば画面が変わる */
export function followLanguage(setting: Language): void {
  now = setting === "system" ? os : setting;
  document.documentElement.lang = now;
}

/**
 * 画面に出す文。日本語と英語を必ず並べて書く（`scripts/wording/pairs.mjs` が、並べていない文を見つける）。
 * モジュールの読み込みのときに 1 度だけ呼ぶと、言語を切り替えても変わらない。描くときに呼ぶ
 */
export const tr = (ja: string, en: string): string => (now === "ja" ? ja : en);

/** 英語の数。`plural(2, "column")` は `2 columns` */
export const plural = (n: number, one: string): string => `${n} ${one}${n === 1 ? "" : "s"}`;
