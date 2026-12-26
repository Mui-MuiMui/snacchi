// design/icon/ の SVG から src-tauri/icons/ を作る。
// 32 px 以下は線がつぶれるので、線を減らした app-icon-small.svg を使う。
// 使い方：node desktop/scripts/build-icons.mjs
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const out = join(root, "desktop/src-tauri/icons");
const cli = createRequire(import.meta.url).resolve("@tauri-apps/cli/tauri.js");
const SMALL = [16, 24, 32];
const LARGE = [48, 64, 128, 256, 512];
// Tauri は先頭の絵をウィンドウのアイコンに使う
const ICO_ORDER = [32, 16, 24, 48, 64, 256];

const tmp = mkdtempSync(join(tmpdir(), "snacchi-icons-"));
try {
  const render = (svg, sizes) =>
    execFileSync(process.execPath, [cli, "icon", join(root, "design/icon", svg), "-o", tmp, "--png", sizes.join(",")], {
      cwd: join(root, "desktop"),
      stdio: ["ignore", "ignore", "inherit"],
    });
  render("app-icon-small.svg", SMALL);
  render("app-icon.svg", LARGE);
  const file = (size) => join(tmp, `${size}x${size}.png`);

  copyFileSync(file(32), join(out, "32x32.png"));
  copyFileSync(file(128), join(out, "128x128.png"));
  copyFileSync(file(512), join(out, "icon.png"));

  const pngs = ICO_ORDER.map((size) => ({ size, data: readFileSync(file(size)) }));
  const head = Buffer.alloc(6 + 16 * pngs.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(pngs.length, 4);
  let offset = head.length;
  pngs.forEach(({ size, data }, i) => {
    const at = 6 + 16 * i;
    head[at] = head[at + 1] = size % 256; // 256 は 0 と書く決まり
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(data.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += data.length;
  });
  writeFileSync(join(out, "icon.ico"), Buffer.concat([head, ...pngs.map((p) => p.data)]));
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
