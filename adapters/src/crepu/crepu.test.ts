// @vitest-environment-options {"url":"https://crepu.net/home"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { beforeEach, describe, expect, it } from "vitest";
import type { ResolveResult } from "../protocol";
import { resolveAt } from "./resolve";

const at = (id: string): void => {
  document.elementFromPoint = () => document.getElementById(id);
};
const fixture: ResolveResult = JSON.parse(readFileSync(pathResolve(import.meta.dirname, "../../fixtures/resolve/crepu-post.json"), "utf8"));

describe("resolveAt", () => {
  beforeEach(() => {
    window.history.pushState({}, "", "/home");
    document.body.innerHTML = `<main id="list">
      <div><a id="link" href="/post/100?x=1">1 時間前</a><p id="text">本文</p></div>
      <div><a href="https://crepu.net/post/200">2 時間前</a></div></main>
      <a id="other" href="https://example.com/post/300">よそのサイト</a><div role="dialog"><p id="dialog"></p></div>`;
  });

  it("触れた場所の近くのリンクから投稿を決める", () => {
    for (const id of ["text", "link"]) {
      at(id);
      expect(resolveAt(document, 0, 0)).toEqual(fixture);
    }
  });

  it("投稿と投稿の間、ダイアログ、よそのサイトのリンクだけの場所では、投稿なし", () => {
    for (const id of ["list", "dialog", "other"]) {
      at(id);
      expect(resolveAt(document, 0, 0)).toEqual({ ok: false, reason: "no_post" });
    }
  });

  it("投稿のページでは、リンクがなくてもその投稿", () => {
    window.history.pushState({}, "", "/post/100");
    at("dialog");
    expect(resolveAt(document, 0, 0)).toEqual(fixture);
  });
});
