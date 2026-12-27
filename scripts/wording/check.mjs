// 利用者の目に触れる文に、rules.mjs の言葉が残っていないかを調べる。見つかったら、場所と直し方を出して失敗する。
// 使い方：node scripts/wording/check.mjs（pnpm check と CI から呼ぶ）
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { headings, words } from "./rules.mjs";
import { visibleText } from "./visible-text.mjs";

const root = fileURLToPath(new URL("../..", import.meta.url));

// 利用者の目に触れる文があるところ。docs/ とコードのコメントは開発者向けなので見ない
const TARGETS = [
  "README.md",
  "docs/images/*.svg",
  ".github/*.md",
  ".github/ISSUE_TEMPLATE/*",
  "desktop/index.html",
  "desktop/src/*",
  "desktop/src-tauri/src/*",
  "desktop/src-tauri/tauri.conf.json",
  "android/app/src/main/*",
  "adapters/src/*",
  "site/src/content/*",
];
const SKIP = /\.test\.tsx?$|^desktop\/src\/bindings\/|\.(?:png|ico|jpg|webp)$/;

const rules = [...words, headings];

const broken = rules.flatMap(({ ng, bad, good }) => [
  ...bad.filter((s) => !ng.test(s)).map((s) => `「${s}」が ${ng} で見つからない`),
  ...good.filter((s) => ng.test(s)).map((s) => `「${s}」が ${ng} に当たってしまう`),
]);
if (broken.length > 0) {
  console.log(`rules.mjs の例と ng が合っていません\n${broken.join("\n")}`);
  process.exit(1);
}

// まだコミットしていない新しいファイルも見る
const listed = execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", ...TARGETS], { cwd: root, encoding: "utf8" });
const files = [...new Set(listed.split("\0"))].filter((f) => f && !SKIP.test(f) && existsSync(`${root}/${f}`));
if (files.length === 0) {
  console.log("調べるファイルが 1 つもありません。check.mjs の TARGETS を確認してください");
  process.exit(1);
}

let found = 0;
for (const file of files) {
  const source = readFileSync(`${root}/${file}`, "utf8");
  const lines = source.split(/\r?\n/);
  visibleText(file, source).split(/\r?\n/).forEach((text, i) => {
    for (const { ng, to } of rules) {
      const hit = ng.exec(text);
      if (!hit) continue;
      found++;
      console.log(`${file}:${i + 1}「${hit[0].trim()}」→ ${to}\n    ${lines[i].trim()}`);
    }
  });
}
if (found > 0) {
  console.log(`\n利用者向けの文に、使わない言葉が ${found} か所あります。言葉の一覧は scripts/wording/rules.mjs`);
  process.exit(1);
}
console.log(`${files.length} ファイルを調べました`);
