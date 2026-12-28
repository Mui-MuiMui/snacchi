import type { SiteId } from "./bindings/SiteId";

// 投稿の文字数。数え方は Android 版（`PostLength.kt`）と同じで、`adapters/fixtures/post-lengths.json` で突き合わせる

const URLS = /https?:\/\/([!-.0->@-~]+)([!-~]*)/g;

/** 前の文字につながるもの：異体字、囲み、結合文字、濁点、肌の色、地域の旗の印 */
const joins = (c: number) => (c >= 0x300 && c <= 0x36f) || c === 0x200d || c === 0x20e3 || c === 0x3099 || c === 0x309a || (c >= 0xfe00 && c <= 0xfe0f) || (c >= 0x1f3fb && c <= 0x1f3ff) || (c >= 0xe0020 && c <= 0xe007f);
const isRegion = (c: number) => c >= 0x1f1e6 && c <= 0x1f1ff;

/** 見た目の 1 文字ずつに分ける */
function letters(text: string): number[][] {
  const out: number[][] = [];
  for (const ch of text.normalize("NFC").replace(/\r\n?/g, "\n")) {
    const c = ch.codePointAt(0)!;
    const last = out[out.length - 1];
    const flag = isRegion(c) && last?.length === 1 && isRegion(last[0]!);
    if (last && (joins(c) || last[last.length - 1] === 0x200d || flag)) last.push(c);
    else out.push([c]);
  }
  return out;
}

/** X の決まり（twitter-text）：欧文は 1、日本語などは 2、絵文字は 1 つで 2 */
const xWeight = (letter: number[]): number => {
  if (letter.some((c) => c >= 0x1f000 || c === 0xfe0f || c === 0x20e3)) return 2;
  return letter.reduce((n, c) => n + (c <= 4351 || (c >= 8192 && c <= 8205) || (c >= 8208 && c <= 8223) || (c >= 8242 && c <= 8247) ? 1 : 2), 0);
};

function measure(text: string, url: (host: string, path: string) => number, weigh: (letter: number[]) => number): number {
  let used = 0;
  const rest = text.replace(URLS, (_, host: string, path: string) => {
    used += url(host, path === "/" ? "" : path);
    return "\u0000"; // 前後の文字がつながらないように
  });
  return letters(rest).reduce((n, l) => n + (l[0] === 0 ? 0 : weigh(l)), used);
}

/** 上限が分かっていて、文を投稿欄に入れられるサイトの文字数。ほかは null */
export function postLength(site: SiteId, text: string): { used: number; max: number } | null {
  switch (site) {
    case "x": return { used: measure(text, () => 23, xWeight), max: 280 };
    case "bluesky": return { used: measure(text, (host, path) => host.length + (path.length > 15 ? 16 : path.length), () => 1), max: 300 };
    default: return null;
  }
}
