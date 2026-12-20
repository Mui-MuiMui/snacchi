import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { PROTOCOL_VERSION, type ResolveResult } from "./protocol";

function fixture(name: string): ResolveResult {
  const path = resolve(import.meta.dirname, `../fixtures/resolve/${name}.json`);
  return JSON.parse(readFileSync(path, "utf8")) as ResolveResult;
}

describe("protocol", () => {
  it("約束のバージョンは 1", () => {
    expect(PROTOCOL_VERSION).toBe(1);
  });

  it("成功の見本は投稿とヒットしたメディアを持つ", () => {
    const r = fixture("x-image");
    if (!r.ok) throw new Error("成功の見本が失敗になっている");
    expect(r.post.site).toBe("x");
    expect(r.hit).toBe(0);
    expect(r.post.media[r.hit ?? -1]?.kind).toBe("image");
  });

  it("失敗の見本は理由を持つ", () => {
    const r = fixture("no-post");
    expect(r).toEqual({ ok: false, reason: "no_post" });
  });
});
