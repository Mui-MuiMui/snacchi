import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { filterPosts, keepOrder, splitMatches, tagName } from "../src/laterFilter.ts";

const { tags, posts, cases } = JSON.parse(readFileSync(new URL("../../adapters/fixtures/later-view.json", import.meta.url), "utf8"));

for (const { name, after, ...query } of cases) {
  test(name, () => assert.deepEqual(filterPosts(posts, tags, query).map((p) => p.url), after));
}

test("一致した部分で区切る", () => {
  assert.deepEqual(splitMatches("Later と later", " LATER "), ["", "Later", " と ", "later", ""]);
  assert.deepEqual(splitMatches("見本", ""), ["見本"]);
});

test("タグの名前は、空白をまとめて 30 文字まで", () => {
  assert.equal(tagName(" お絵\nかき  練習 "), "お絵 かき 練習");
  assert.equal([...tagName("𠮟".repeat(40))].length, 30);
});

test("開いている間は並びを動かさず、新しいタグは後ろに足す", () => {
  assert.deepEqual(keepOrder(["a", "b", "c"], ["d", "c", "a"]), ["a", "c", "d"]);
});
