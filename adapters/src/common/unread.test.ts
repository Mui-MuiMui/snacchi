import { beforeEach, describe, expect, it } from "vitest";
import { Unread } from "./unread";

let posts: number[] = [];
let feed = "/home";
// 再読み込みでは、ページの中の状態は消えて sessionStorage だけが残る
const load = (...stamps: number[]) => {
  posts = stamps;
  return new Unread(window, () => posts, () => feed);
};

describe("Unread", () => {
  beforeEach(() => {
    sessionStorage.clear();
    feed = "/home";
  });

  it("最初に見た一覧を基準にし、再読み込みのたびに増えた分を足して数える", () => {
    expect(load(3, 2, 1).count()).toBe(0);
    expect(load(4, 3, 2).count()).toBe(1);
    expect(load(6, 5, 4).count()).toBe(3);
  });

  it("触ったら 0 になり、次の再読み込みはそこから数える", () => {
    load(1).count();
    const u = load(3, 2, 1);
    expect(u.count()).toBe(2);
    window.dispatchEvent(new Event("wheel"));
    expect(u.count()).toBe(0);
    posts = [4, 3, 2, 1]; // 触ったあとに自分で読み込んだ分は新着ではない
    expect(u.count()).toBe(0);
    u.refresh(false);
    expect(load(5, 4, 3).count()).toBe(1);
  });

  it("一覧がまだなければ null で、基準も変えない", () => {
    load(1).count();
    const u = load();
    expect(u.count()).toBeNull();
    posts = [2, 1];
    expect(u.count()).toBe(1);
  });

  it("一覧ごとに別々に数え、壊れた記録は捨てる", () => {
    load(9).count();
    feed = "/following";
    expect(load(5).count()).toBe(0);
    sessionStorage.setItem("__snacchi_read", "{broken");
    expect(load(7).count()).toBe(0);
    expect(load(8, 7).count()).toBe(1);
  });
});
