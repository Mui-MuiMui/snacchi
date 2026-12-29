// サイトごとに src/<site>/index.ts を 1 ファイルにまとめて dist/<site>.js を作る。
import { build } from "esbuild";

const sites = ["x", "bluesky", "pommu", "chiact", "mixi2", "crepu", "misskey_io", "threads", "web"];

await build({
  entryPoints: Object.fromEntries(sites.map((s) => [s, `src/${s}/index.ts`])),
  outdir: "dist",
  bundle: true,
  format: "iife",
  target: "chrome120",
  minify: false,
  logLevel: "info",
});
