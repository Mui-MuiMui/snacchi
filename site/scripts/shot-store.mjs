// 撮った画面を src/shots/<言語>/<名前>.webp に、囲む場所を src/shots/<言語>/<名前>.json に置く。
// 枠線と番号は画像に焼き込まず、サイトの部品（src/components/Shot.astro）が重ねる。画像だけ差し替えられる
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const root = fileURLToPath(new URL("../src/shots/", import.meta.url));
const percent = (n, whole) => Math.round((n / whole) * 1000) / 10;

/** `marks` は、元の画像の px での [左, 上, 右, 下]。`scale` は、置く画像の大きさ */
export async function saveShot(lang, name, png, marks, scale = 1) {
  const image = sharp(png);
  const { width, height } = await image.metadata();
  mkdirSync(`${root}${lang}`, { recursive: true });
  await image.resize({ width: Math.round(width * scale) }).webp({ quality: 88 }).toFile(`${root}${lang}/${name}.webp`);
  const boxes = marks.map(([l, t, r, b]) => ({ x: percent(l, width), y: percent(t, height), w: percent(r - l, width), h: percent(b - t, height) }));
  writeFileSync(`${root}${lang}/${name}.json`, `${JSON.stringify(boxes)}\n`);
  console.log(`${lang}/${name}（囲み ${boxes.length}）`);
}
