// @vitest-environment-options {"url":"https://x.com/home"}
import { beforeEach, describe, expect, it } from "vitest";
import { HomeLists } from "./home-lists";

const request = (listId: unknown, name = "ListLatestTweetsTimeline") =>
  new URL(`https://x.com/i/api/graphql/abc/${name}?variables=${encodeURIComponent(JSON.stringify({ listId, count: 20 }))}`);
const select = (name: string, tabs = ["おすすめ", "フォロー中", "絵", "友だち"]) => {
  document.body.innerHTML = tabs.map((t) => `<div role="tab" aria-selected="${t === name}">${t}</div>`).join("");
};

describe("ホームで出ているリスト", () => {
  let lists: HomeLists;
  const later = () => new Promise((r) => setTimeout(r, 0));
  const load = async (url: URL) => { lists.asked(url); await later(); lists.answered(url); };
  beforeEach(() => {
    history.replaceState({}, "", "/home");
    lists = new HomeLists(window);
  });

  it("タブを行き来しても、それぞれのリストを答える", async () => {
    select("絵");
    expect(lists.shown()).toEqual({ id: null });
    await load(request("111"));
    select("友だち");
    expect(lists.shown()).toEqual({ id: null });
    await load(request("222", "ListRankedTweetsTimeline"));
    expect(lists.shown()).toEqual({ id: "222" });
    select("絵"); // X は読み込み直さないことがある
    expect(lists.shown()).toEqual({ id: "111" });
    select("フォロー中");
    expect(lists.shown()).toBeNull();
  });

  it("待つ間にタブを変えたら覚えない", async () => {
    select("絵");
    const url = request("111");
    lists.asked(url);
    await later();
    select("友だち");
    lists.answered(url);
    expect(lists.shown()).toEqual({ id: null });
    select("絵");
    expect(lists.shown()).toEqual({ id: null });
  });

  it("通信のあとでタブの表示が変わっても、押したタブのリストとして覚える", async () => {
    select("絵");
    const url = request("222");
    lists.asked(url);
    select("友だち");
    await later();
    lists.answered(url);
    expect(lists.shown()).toEqual({ id: "222" });
  });

  it("おすすめを出している間に届いたリストや、リストでない通信は数えない", async () => {
    select("おすすめ");
    const early = request("333");
    lists.asked(early);
    await later();
    select("絵");
    lists.answered(early);
    await load(request("111", "HomeLatestTimeline"));
    await load(request('1"/../x'));
    await load(request(null));
    await load(new URL("https://x.com/i/api/graphql/abc/ListLatestTweetsTimeline?variables=x"));
    expect(lists.shown()).toEqual({ id: null });
  });

  it("並びが変わったあとと、ホームの外では答えない", async () => {
    select("絵");
    await load(request("111"));
    select("絵", ["おすすめ", "フォロー中", "友だち", "絵"]);
    expect(lists.shown()).toEqual({ id: null });
    select("絵");
    expect(lists.shown()).toEqual({ id: "111" });
    history.replaceState({}, "", "/i/lists/999");
    expect(lists.shown()).toBeNull();
  });
});
