import { describe, expect, it } from "vitest";
import cases from "../../fixtures/post-lengths.json";
import { postLength } from "../../../desktop/src/postLength";

// 枠の UI（desktop/src）にはテストの仕組みがないので、同じ見本を読むここで確かめる
describe("投稿の文字数", () => {
  it.each(cases)("$name", ({ text, x, bluesky }) => {
    expect(postLength("x", text)?.used).toBe(x);
    expect(postLength("bluesky", text)?.used).toBe(bluesky);
  });
});
