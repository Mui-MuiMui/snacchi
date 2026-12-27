// ビルドしたサイトの中のリンクと、ページの中の見出しへのリンクが、すべてつながっているかを調べる
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const BASE = "/snacchi";
const dist = fileURLToPath(new URL("../dist", import.meta.url));
const pages = readdirSync(dist, { recursive: true }).filter((f) => f.endsWith(".html")).map((f) => f.replaceAll("\\", "/"));
const html = new Map(pages.map((f) => [f, readFileSync(join(dist, f), "utf8")]));

const broken = [];
for (const [page, source] of html) {
  const here = new URL(`https://site${BASE}/${page.replace(/index\.html$/, "")}`);
  for (const [, , link] of source.matchAll(/<(?:a|link|img|script)\b[^>]*?\s(href|src)="([^"]*)"/g)) {
    const url = new URL(link.replaceAll("&amp;", "&"), here);
    if (url.origin !== here.origin) continue;
    let file = decodeURI(url.pathname).slice(BASE.length + 1);
    const at = join(dist, file);
    if (!url.pathname.startsWith(`${BASE}/`) || !existsSync(at)) {
      broken.push(`${page}: ${link}`);
      continue;
    }
    if (statSync(at).isDirectory()) file = `${file.replace(/\/?$/, "/")}index.html`.replace(/^\//, "");
    const id = decodeURIComponent(url.hash.slice(1));
    if (id && !html.get(file)?.includes(`id="${id}"`)) broken.push(`${page}: ${link}（見出しがない）`);
  }
}
if (pages.length === 0 || broken.length > 0) {
  console.log(`つながっていないリンク:\n${broken.join("\n") || "（ページがない）"}`);
  process.exit(1);
}
console.log(`リンクはすべてつながっています（${pages.length} ページ）`);
