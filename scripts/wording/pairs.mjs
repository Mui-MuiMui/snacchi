// アプリの画面・通知・エラーの文が、日本語と英語の両方で書いてあるかを調べる。片方だけの文があれば、場所を出して失敗する。
// 使い方：node scripts/wording/pairs.mjs（pnpm check と CI から呼ぶ）
//
// 文は、3 つの言語とも `tr("日本語", "English")` と並べて書く（Rust は `tr!` も使う）。引数が足りなければコンパイルも通らないので、
// ここで見つけるのは、`tr` に入れ忘れた文と、英語の側に残った日本語
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { visibleText } from "./visible-text.mjs";

const root = fileURLToPath(new URL("../..", import.meta.url));

const TARGETS = ["desktop/src/*.ts", "desktop/src/*.tsx", "desktop/src-tauri/src/*.rs", "android/app/src/main/java/*.kt"];
// `tr` を定義するところ、開発のときだけ使うもの、書き出した型
const SKIP = /\/lang\.(?:ts|rs)$|\/Lang\.kt$|^desktop\/src\/(?:dev|bindings)\//;

const JAPANESE = /[\u3041-\u30ff\u3400-\u9fff「」（）：、。〜]/;

// 訳さないもの
const ALLOWED = [
  /"日本語"/, // 言語の名前は、その言語で書く
  /"くるっぷ", "ぷ"/, // サイトの名前とマーク。英語の名前は同じ定義の `nameEn`
  /[「」『』（）【】、。]{4,}/, // URL の終わりを見つけるための記号
  /'[^']'/g, // Rust の 1 文字
];
// 画面に出ないもの
const NOT_SHOWN = /(?:\.expect(?:_err)?|println!)\(\s*$/;

// 英語だけの文。`tr` を通っていない、画面に出る場所の英字を見る
const ENGLISH_ONLY = [
  />\s*[^<>{}=;]*[A-Za-z]{2}[^<>{}=;]*<\/\w+>/,
  /\b(?:aria-label|title|placeholder|alt|label|text|action|button)="[^"]*[A-Za-z]{2}[^"]*"/,
  /#\[error\("[^"{]*[A-Za-z]{2}/,
  /\b(?:Text|Notice|fail|Exception)\("[^"$]*[A-Za-z]{2}[^"]*"/,
  /\b(?:message|contentDescription) = "[^"$]*[A-Za-z]{2}[^"]*"/,
];
const SAME_IN_BOTH = />\s*URL\s*<|"(?:URL|OK|https:\/\/|snacchi[^"]*)"/;

/** 文字列の終わりの次。`${…}` の中の文字列も飛ばす */
function afterString(code, start) {
  const quote = code[start];
  for (let i = start + 1; i < code.length; i++) {
    if (code[i] === "\\") i++;
    else if (code[i] === quote) return i + 1;
    else if (code[i] === "$" && code[i + 1] === "{") i = afterBlock(code, i + 1) - 1;
  }
  return code.length;
}

/** 開き括弧に対応する閉じ括弧の次。`onComma` には、いちばん外側のカンマの位置を渡す */
function afterBlock(code, start, onComma = () => {}) {
  let depth = 0;
  for (let i = start; i < code.length; i++) {
    const c = code[i];
    if (c === '"' || c === "`") i = afterString(code, i) - 1;
    else if ("([{".includes(c)) depth++;
    else if (")]}".includes(c) && --depth === 0) return i + 1;
    else if (c === "," && depth === 1) onComma(i);
  }
  return code.length;
}

/** `path` の中の、直すべきところ。`{ at, why }` の並び */
function problems(path, source) {
  const code = visibleText(path, source);
  const found = [];
  let rest = code; // `tr(…)` を空白にしたもの
  for (const m of code.matchAll(/\b(?:tr!?|either)\(/g)) {
    const open = m.index + m[0].length - 1;
    const commas = [];
    const end = afterBlock(code, open, (i) => commas.push(i));
    const [ja, en = ""] = [open, ...commas].map((from, i) => code.slice(from + 1, commas[i] ?? end - 1).trim());
    if (/^["`]/.test(ja) && !JAPANESE.test(ja)) found.push({ at: open, why: "1 つ目に日本語がない" });
    if (en === "" || /^(""|``)$/.test(en)) found.push({ at: open, why: "英語がない" });
    else if (JAPANESE.test(en)) found.push({ at: open, why: "英語の中に日本語がある" });
    rest = rest.slice(0, m.index) + code.slice(m.index, end).replace(/[^\n]/g, " ") + rest.slice(end);
  }
  let from = 0;
  for (const line of rest.split("\n")) {
    const text = ALLOWED.reduce((t, a) => t.replace(a, (s) => " ".repeat(s.length)), line);
    const ja = JAPANESE.exec(text);
    const quote = ja && text.lastIndexOf('"', ja.index);
    if (ja && !NOT_SHOWN.test(rest.slice(0, from + Math.max(quote, 0)))) found.push({ at: from + ja.index, why: "日本語だけの文。tr(\"日本語\", \"English\") と書く" });
    if (!SAME_IN_BOTH.test(line) && ENGLISH_ONLY.some((e) => e.test(line))) found.push({ at: from, why: "英語だけの文。tr(\"日本語\", \"English\") と書く" });
    from += line.length + 1;
  }
  return found;
}

// 見つけられることを、毎回確かめる
const EXAMPLES = [
  ["a.tsx", "<b>設定</b>", 1],
  ["a.tsx", "<b>Settings</b>", 1],
  ["a.tsx", '<b title="設定">{x}</b>', 1],
  ["a.tsx", '<b>{tr("設定", "設定")}</b>', 1],
  ["a.tsx", '<b>{tr("Settings", "Settings")}</b>', 1],
  ["a.tsx", '<b>{tr("設定", "")}</b>', 1],
  ["a.tsx", '<b>{tr("設定", "Settings")}</b> // 設定', 0],
  ["a.tsx", "tr(`${n} 個${x ? `（${x}）` : \"\"}`, `${n}${x ? ` (${x})` : \"\"}`)", 0],
  ["a.rs", '#[error("壊れています: {0}")]', 1],
  ["a.rs", '#[error("Broken: {0}")]', 1],
  ["a.rs", '#[error("{}", tr!("壊れています: {}", "Broken: {}", .0))]', 0],
  ["a.rs", 'x.expect("ある")', 0],
  ["a.kt", 'Text("保存")', 1],
  ["a.kt", 'Text("Save")', 1],
  ["a.kt", 'Text(tr("$n 個", "${plural(n, "column")}"))', 0],
];
const broken = EXAMPLES.filter(([path, code, count]) => problems(path, code).length !== count);
if (broken.length > 0) {
  console.log(`例のとおりに見つけられません\n${broken.map(([, code]) => code).join("\n")}`);
  process.exit(1);
}

// まだコミットしていない新しいファイルも見る
const listed = execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", ...TARGETS], { cwd: root, encoding: "utf8" });
const files = [...new Set(listed.split("\0"))].filter((f) => f && !SKIP.test(f) && !/\.test\.tsx?$/.test(f) && existsSync(`${root}/${f}`));
const pairs = files.reduce((n, f) => n + (readFileSync(`${root}/${f}`, "utf8").match(/\btr!?\(/g)?.length ?? 0), 0);
if (pairs === 0) {
  console.log("tr を使っている文が 1 つもありません。TARGETS を確認してください");
  process.exit(1);
}

let count = 0;
for (const file of files) {
  const source = readFileSync(`${root}/${file}`, "utf8").replaceAll("\r\n", "\n");
  const lines = source.split("\n");
  for (const { at, why } of problems(file, source)) {
    const line = source.slice(0, at).split("\n").length;
    count++;
    console.log(`${file}:${line} ${why}\n    ${lines[line - 1].trim()}`);
  }
}
if (count > 0) {
  console.log(`\n日本語と英語がそろっていない文が ${count} か所あります`);
  process.exit(1);
}
console.log(`${files.length} ファイルの ${pairs} 個の文を調べました`);
