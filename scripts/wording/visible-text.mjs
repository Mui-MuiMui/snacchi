// ソースのコメントを空白に置き換えて、文字列や JSX の文だけを残す。行番号は元のまま。
// コード側の日本語は、コメントでなければ画面・通知・エラーの文なので、これで利用者の目に触れる文が取れる
const TOKENS = [
  String.raw`(?<comment>\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$)|<!--[\s\S]*?(?:-->|$))`,
  String.raw`r(?<hash>#*)"[\s\S]*?"\k<hash>`, // Rust の生の文字列
  String.raw`"""[\s\S]*?"""`, // Kotlin の複数行の文字列
  String.raw`"(?:\\[\s\S]|[^"\\])*"`,
  "`(?:\\\\[\\s\\S]|[^`\\\\])*`", // TypeScript のテンプレート文字列
  String.raw`'(?:\\[^\n]|[^'\\\n])'`, // '"' のような 1 文字。Rust の 'a（ライフタイム）は当たらない
];
const TOKEN = new RegExp(TOKENS.join("|"), "g");

export function visibleText(path, source) {
  if (/\.(mdx?|ya?ml)$/.test(path)) return source;
  // Rust の単体テストは、ファイルの末尾の mod tests にまとまっている
  const code = path.endsWith(".rs") ? source.replace(/^#\[cfg\(test\)\]\r?\nmod tests \{[\s\S]*/m, "") : source;
  return code.replace(TOKEN, (token, ...rest) => (rest.at(-1).comment === undefined ? token : token.replace(/[^\n]/g, " ")));
}
