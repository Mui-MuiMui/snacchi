const MAX_ICONS = 5;
/** 表示する大きさ（36 dp）を、画素の細かい画面でも足りるように見積もったもの */
const ENOUGH = 96;

// ページが指定しているアイコンの URL。先頭ほど、小さな四角に大きく出すのに向く。
// ホーム画面用（apple-touch-icon）は背景まで塗ってあるので先にし、小さいものと、どのサイトにもありうる /favicon.ico を最後にする
export function pageIcons(doc: Document, page: string = doc.location.href): string[] {
  const links = Array.from(doc.querySelectorAll<HTMLLinkElement>("link[rel][href]"));
  const scored = links.flatMap((link) => {
    const score = scoreOf(link);
    return score === null ? [] : [{ url: link.href, score }];
  });
  scored.sort((a, b) => b.score - a.score);
  const fallback = new URL("/favicon.ico", page).href;
  // 先に切ると、小さいものが多いページで /favicon.ico が残らない
  const listed = [...new Set(scored.map((s) => s.url))].filter((u) => usable(u) && u !== fallback).slice(0, MAX_ICONS - 1);
  return [...listed, ...(usable(fallback) ? [fallback] : [])];
}

const usable = (url: string): boolean => /^(https:\/\/|data:image\/)/i.test(url);

// アイコンでなければ null
function scoreOf(link: HTMLLinkElement): number | null {
  const rel = link.rel.toLowerCase().split(/\s+/);
  const touch = rel.some((r) => r.startsWith("apple-touch-icon"));
  if (!touch && !rel.includes("icon")) return null;
  const size = Math.max(0, ...[...(link.getAttribute("sizes") ?? "").matchAll(/(\d+)x\d+/gi)].map((m) => Number(m[1])));
  if (touch) return 3000 + Math.min(size || ENOUGH * 2, 999);
  // 暗い画面用は、白い下地に載せると見えないことがある
  const dark = /prefers-color-scheme:\s*dark/i.test(link.media) ? -500 : 0;
  if (size >= ENOUGH) return 2000 + dark - Math.min(size, 999) / 1000;
  const vector = link.type === "image/svg+xml" || /\.svg($|[?#])/i.test(link.href);
  return (vector ? 1500 : 1000 + size) + dark;
}
