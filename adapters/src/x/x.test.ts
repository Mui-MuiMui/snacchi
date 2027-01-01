// @vitest-environment-options {"url":"https://x.com/home"}
import { readFileSync } from "node:fs";
import { resolve as pathResolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { takeBackRightClick } from "../common/take-back-right-click";
import type { ResolveResult } from "../protocol";
import { HomeLists } from "./home-lists";
import { hookNetwork } from "./hooks";
import { refresh } from "./new-items";
import { layout } from "../common/layout-stub";
import { nameAt, resolveAt, textAt, thumbAt } from "./resolve";
import { PostStore } from "./store";

const fixture = (name: string): ResolveResult =>
  JSON.parse(readFileSync(pathResolve(import.meta.dirname, `../../fixtures/resolve/${name}.json`), "utf8"));

// X の応答の構造をまねた合成データ
const tweet = (restId: string, media: unknown[]) => ({
  rest_id: restId,
  legacy: { extended_entities: { media } },
});
const photo = (id: string) => ({ type: "photo", media_url_https: `https://pbs.twimg.com/media/${id}.jpg` });
const video = (key: string, variants: unknown[]) => ({
  type: "video",
  media_key: key,
  video_info: { variants },
});
const mp4 = (bitrate: number, name: string) => ({
  content_type: "video/mp4",
  bitrate,
  url: `https://video.twimg.com/ext_tw_video/2000000000000000001/pu/vid/avc1/1280x720/${name}.mp4?tag=12`,
});
const hls = { content_type: "application/x-mpegURL", url: "https://video.twimg.com/x.m3u8" };
const wrap = (...tweets: unknown[]) =>
  JSON.stringify({ data: { home: { instructions: [{ entries: tweets.map((t) => ({ content: { result: t } })) }] } } });

// X の構造をまねた HTML。status リンクは日時のリンク、画像は tweetPhoto、動画は videoPlayer
const article = (account: string, id: string, inner: string) =>
  `<article><a href="/${account}/status/${id}?s=20&t=zzz"><time>1h</time></a>${inner}</article>`;
const photoHtml = (id: string) =>
  `<div data-testid="tweetPhoto"><img src="https://pbs.twimg.com/media/${id}?format=jpg&name=small"></div>`;

function at(el: Element | null) {
  document.elementFromPoint = () => el;
}

describe("PostStore", () => {
  it("最高ビットレートの mp4 だけを選ぶ", () => {
    const s = new PostStore();
    s.ingest(wrap(tweet("1", [video("13_1", [mp4(256000, "low"), hls, mp4(2176000, "high"), mp4(832000, "mid")])])));
    const v = s.get("1")?.[0];
    expect(v).toMatchObject({ kind: "video", mediaId: "13_1" });
    expect(v?.url).toContain("high.mp4");
  });

  it("mp4 がない動画は覚えない", () => {
    const s = new PostStore();
    s.ingest(wrap(tweet("1", [video("13_1", [hls])])));
    expect(s.get("1")).toBeUndefined();
  });

  it("画像は元のサイズの URL と画像 ID を持つ", () => {
    const s = new PostStore();
    s.ingest(wrap(tweet("2", [photo("AAA_bbb-1"), photo("CCC")])));
    expect(s.get("2")).toEqual([
      { kind: "image", mediaId: "AAA_bbb-1", ext: "jpg", url: "https://pbs.twimg.com/media/AAA_bbb-1?format=jpg&name=orig" },
      { kind: "image", mediaId: "CCC", ext: "jpg", url: "https://pbs.twimg.com/media/CCC?format=jpg&name=orig" },
    ]);
  });

  it("入れ子の投稿（引用・リポスト）も覚え、壊れた JSON は無視する", () => {
    const s = new PostStore();
    s.ingest(wrap({ rest_id: "9", legacy: {}, quoted: tweet("3", [photo("QQQ")]) }));
    s.ingest("not json");
    expect(s.get("3")).toHaveLength(1);
  });

  it("危ない形の画像 URL は捨てる", () => {
    const s = new PostStore();
    s.ingest(wrap(tweet("4", [{ type: "photo", media_url_https: "https://evil.example/media/AAA.jpg" }])));
    expect(s.get("4")).toBeUndefined();
  });
});

describe("resolveAt", () => {
  let store: PostStore;
  beforeEach(() => {
    store = new PostStore();
    document.body.innerHTML = "";
  });

  it("画像の上：投稿 URL を正規化し、押した画像の index を返す", () => {
    store.ingest(wrap(tweet("1000000000000000001", [photo("AAAAAAAAAAAAAAA"), photo("BBBBBBBBBBBBBBB")])));
    document.body.innerHTML = article(
      "sample_user",
      "1000000000000000001",
      photoHtml("AAAAAAAAAAAAAAA") + photoHtml("BBBBBBBBBBBBBBB"),
    );
    at(document.querySelectorAll("img")[1] ?? null);
    const r = resolveAt(document, store, 1, 1);
    expect(r).toMatchObject({ ok: true, hit: 1, post: { url: "https://x.com/sample_user/status/1000000000000000001" } });
    if (r.ok) expect(r.post.media.map((m) => m.mediaId)).toEqual(["AAAAAAAAAAAAAAA", "BBBBBBBBBBBBBBB"]);
  });

  it("見本（x-image）と同じ形を返す", () => {
    store.ingest(wrap(tweet("1000000000000000001", [photo("AAAAAAAAAAAAAAA")])));
    document.body.innerHTML = article("sample_user", "1000000000000000001", photoHtml("AAAAAAAAAAAAAAA"));
    at(document.querySelector("img"));
    expect(resolveAt(document, store, 1, 1)).toEqual(fixture("x-image"));
  });

  it("動画の上：最高画質の mp4 を返す（見本 x-video）", () => {
    const high = "https://video.twimg.com/ext_tw_video/2000000000000000001/pu/vid/avc1/1280x720/sample-high.mp4";
    store.ingest(
      wrap(
        tweet("1000000000000000002", [
          video("13_2000000000000000001", [
            { content_type: "video/mp4", bitrate: 832000, url: high.replace("high", "low") },
            { content_type: "video/mp4", bitrate: 2176000, url: high },
          ]),
        ]),
      ),
    );
    document.body.innerHTML = article(
      "sample_user",
      "1000000000000000002",
      '<div data-testid="videoPlayer"><video></video></div>',
    );
    at(document.querySelector("video"));
    expect(resolveAt(document, store, 1, 1)).toEqual(fixture("x-video"));
  });

  it("動画の URL を取れていなくても、投稿の URL は返す", () => {
    document.body.innerHTML = article("u", "5", '<div data-testid="videoPlayer"><video></video></div>');
    at(document.querySelector("video"));
    expect(resolveAt(document, store, 1, 1)).toMatchObject({ ok: true, hit: null, post: { url: "https://x.com/u/status/5", media: [] } });
  });

  it("動画付きの投稿を引用した投稿：外側の投稿を返す。引用の中を押しても同じ", () => {
    const quote = '<article><a href="/other/status/9">元</a><video></video></article>';
    document.body.innerHTML = `<article><div>${quote}</div><a href="/u/status/5">1h</a><p id="t">x</p></article>`;
    for (const el of [document.getElementById("t"), document.querySelector("video")]) {
      at(el);
      expect(resolveAt(document, store, 1, 1)).toMatchObject({ ok: true, post: { url: "https://x.com/u/status/5" } });
    }
  });

  it("リポスト：リポストの番号のリンクしかなくても、元の投稿の URL・本文・動画を返す", () => {
    const original = {
      ...tweet("70", [video("13_7", [mp4(1, "v")])]),
      core: { user_results: { result: { core: { screen_name: "author" } } } },
    };
    original.legacy = { ...original.legacy, full_text: "元の本文" } as typeof original.legacy;
    for (const result of [original, { __typename: "TweetWithVisibilityResults", tweet: original }]) {
      const s = new PostStore();
      s.ingest(wrap({ rest_id: "71", legacy: { full_text: "RT @author: 元の…", retweeted_status_result: { result } } }));
      document.body.innerHTML = article("reposter", "71", "<video></video>");
      at(document.querySelector("video"));
      expect(resolveAt(document, s, 1, 1)).toMatchObject({
        ok: true,
        hit: 0,
        post: { postId: "70", account: "author", url: "https://x.com/author/status/70", media: [{ kind: "video" }] },
      });
      expect(textAt(document, s, 1, 1)).toBe("元の本文");
    }
  });

  it("応答を取れていなくても、画面の画像から返す", () => {
    document.body.innerHTML = article("u", "6", photoHtml("ZZZ"));
    at(document.querySelector("img"));
    const r = resolveAt(document, store, 1, 1);
    expect(r).toMatchObject({ ok: true, hit: 0 });
    if (r.ok) expect(r.post.media[0]?.url).toBe("https://pbs.twimg.com/media/ZZZ?format=jpg&name=orig");
  });

  it("本文など、メディアでないところは hit が null", () => {
    store.ingest(wrap(tweet("7", [photo("AAA")])));
    document.body.innerHTML = article("u", "7", `<p id="t">text</p>${photoHtml("AAA")}`);
    at(document.getElementById("t"));
    expect(resolveAt(document, store, 1, 1)).toMatchObject({ ok: true, hit: null });
  });

  it("投稿の外は no_post（見本）", () => {
    document.body.innerHTML = "<div id='o'></div>";
    at(document.getElementById("o"));
    expect(resolveAt(document, store, 1, 1)).toEqual(fixture("no-post"));
  });

  it("account が不正な status リンクは投稿として扱わない", () => {
    document.body.innerHTML = `<article><a href="/a%2Fb/status/1"><time>1h</time></a><p id="t">x</p></article>`;
    at(document.getElementById("t"));
    expect(resolveAt(document, store, 1, 1)).toEqual({ ok: false, reason: "no_post" });
  });
});

// 広告には、日時のリンクも投稿の番号もない。画像はカードの中にあり、リンクは広告主のサイトへ行く
describe("広告の投稿", () => {
  const ad = (id: string, text: string, rest: { media?: unknown[]; card?: unknown } = {}) => ({
    rest_id: id,
    core: { user_results: { result: { core: { screen_name: "Sample_Ad" } } } },
    legacy: { full_text: text, extended_entities: { media: rest.media ?? [] } },
    card: rest.card,
  });
  const unified = (media: Record<string, unknown>) => ({
    legacy: { name: "unified_card", binding_values: [{ key: "unified_card", value: { string_value: JSON.stringify({ media_entities: media }).replaceAll("/", "\\/") } }] },
  });
  const show = (text: string, inner = "") => {
    document.body.innerHTML =
      `<article><a href="/Sample_Ad" role="link"><img src="https://pbs.twimg.com/profile_images/1/a.jpg"></a>` +
      `<div data-testid="User-Name"><a href="/Sample_Ad" role="link">広告の人</a><a href="/Sample_Ad" role="link">@Sample_Ad</a></div>` +
      `<div data-testid="tweetText"><p id="t">${text}</p></div>${inner}<span>広告</span></article>`;
    at(document.getElementById("t"));
  };
  // 画像の上には、背景画像の div（id を付けたもの）が重なっている
  const cardHtml = (...ids: string[]) =>
    `<div data-testid="card.wrapper">${ids.map((i) => `<a role="link" href="https://ad.example/"><div><div id="${i}"></div><img src="https://pbs.twimg.com/media/${i}?format=jpg&name=small"></div></a>`).join("")}</div>`;
  const storeOf = (...tweets: unknown[]): PostStore => {
    const s = new PostStore();
    s.ingest(wrap(...tweets));
    return s;
  };
  const url = (id: string) => ({ ok: true, post: { account: "Sample_Ad", url: `https://x.com/Sample_Ad/status/${id}` } });

  it("本文から投稿を見つけ、URL・本文・名前・画像を返す", () => {
    const s = storeOf(ad("80", "買って ね", { media: [photo("AAA")] }), ad("81", "別の広告"));
    show("買って\nね", photoHtml("AAA"));
    expect(resolveAt(document, s, 1, 1)).toMatchObject({ ...url("80"), hit: null });
    expect(textAt(document, s, 1, 1)).toBe("買って ね");
    expect(nameAt(document, s, 1, 1)).toBe("広告の人");
    at(document.querySelector('[data-testid="tweetPhoto"] img'));
    expect(resolveAt(document, s, 1, 1)).toMatchObject({ ...url("80"), hit: 0 });
  });

  it("同じ本文の広告は、画像で見分ける。見分けられなければ no_post", () => {
    const s = storeOf(ad("80", "同じ", { media: [photo("AAA")] }), ad("81", "同じ", { media: [photo("BBB")] }));
    show("同じ", photoHtml("AAA"));
    expect(resolveAt(document, s, 1, 1)).toMatchObject(url("80"));
    show("同じ");
    expect(resolveAt(document, s, 1, 1)).toEqual({ ok: false, reason: "no_post" });
  });

  it("本文のない広告は、画像が同じときだけ見つける", () => {
    const s = storeOf(ad("80", "", { media: [photo("AAA")] }));
    show("", photoHtml("AAA"));
    expect(resolveAt(document, s, 1, 1)).toMatchObject(url("80"));
    show("", photoHtml("ZZZ"));
    expect(resolveAt(document, s, 1, 1)).toEqual({ ok: false, reason: "no_post" });
  });

  it("カードに入った画像と動画も保存できる", () => {
    const s = storeOf(ad("80", "カード", { card: unified({ a: photo("CCC"), b: video("13_8", [mp4(1, "v")]) }) }));
    show("カード", cardHtml("CCC"));
    at(document.getElementById("CCC"));
    expect(resolveAt(document, s, 1, 1)).toMatchObject({ ...url("80"), hit: 0 });
    const r = resolveAt(document, s, 1, 1);
    if (r.ok) expect(r.post.media.map((m) => m.kind)).toEqual(["image", "video"]);
  });

  it("カードの JSON を読めなくても、画面の画像から返す。並んだ画像は、押したものを選ぶ", () => {
    const s = storeOf(ad("80", "カード", { card: { legacy: { binding_values: "?" } } }));
    show("カード", cardHtml("CCC", "DDD"));
    at(document.getElementById("DDD"));
    expect(resolveAt(document, s, 1, 1)).toMatchObject({ ...url("80"), hit: 1 });
    expect(thumbAt(document, s, 1, 1)).toContain("/media/CCC");
  });

  it("カルーセル：絵文字入りの本文でも見つけ、画像がまだ入っていない枠では画像を選ばない", () => {
    const s = storeOf(ad("80", "新色🎨が\n登場❤\uFE0F https://t.co/card", { card: unified({ a: photo("CCC"), b: photo("DDD"), c: photo("EEE") }) }));
    show('<span>新色</span><img alt="🎨" src="https://abs.twimg.com/emoji/v2/svg/1f3a8.svg"><span>が\n登場</span><img alt="❤">',
      cardHtml("CCC", "DDD").replace(/<\/div>$/, '<div id="empty"></div></div>'));
    at(document.getElementById("DDD"));
    expect(resolveAt(document, s, 1, 1)).toMatchObject({ ...url("80"), hit: 1 });
    at(document.getElementById("empty"));
    const r = resolveAt(document, s, 1, 1);
    expect(r).toMatchObject({ ...url("80"), hit: null });
    if (r.ok) expect(r.post.media).toHaveLength(3);
  });

  it("見つからないとき、引用された投稿と取り違えない", () => {
    show("知らない広告", '<div role="link"><a href="/other/status/9"><time>1h</time></a></div>');
    expect(resolveAt(document, new PostStore(), 1, 1)).toEqual({ ok: false, reason: "no_post" });
  });
});

describe("textAt", () => {
  const press = (store: PostStore, inner: string): string | null => {
    document.body.innerHTML = article("u", "1", `<p id="t">x</p>${inner}`);
    at(document.getElementById("t"));
    return textAt(document, store, 1, 1);
  };
  const shown = '<div data-testid="tweetText" dir="auto" lang="ja">画面の本文</div>';
  const stored = (rest: object): PostStore => {
    const s = new PostStore();
    s.ingest(wrap({ rest_id: "1", ...rest }));
    return s;
  };

  it("応答の本文を、画面と同じ見た目に直して返す", () => {
    const s = stored({
      legacy: {
        full_text: "@someone A &amp; B &lt;3 https://t.co/link 😀 https://t.co/photo",
        display_text_range: [9, 40],
        entities: { urls: [{ url: "https://t.co/link", expanded_url: "https://example.com/a" }], media: [{ url: "https://t.co/photo" }] },
      },
    });
    expect(press(s, shown)).toBe("A & B <3 https://example.com/a 😀");
  });

  it("引用した投稿の URL は省く", () => {
    const s = stored({ legacy: { full_text: "これ https://t.co/quote", quoted_status_permalink: { url: "https://t.co/quote" } } });
    expect(press(s, shown)).toBe("これ");
  });

  it("長い投稿は全文を返す", () => {
    const s = stored({
      legacy: { full_text: "途中まで… https://t.co/more", display_text_range: [2, 5] },
      note_tweet: { note_tweet_results: { result: { text: "途中までと残り https://t.co/x", entity_set: { urls: [{ url: "https://t.co/x", expanded_url: "https://example.com/" }] } } } },
    });
    expect(press(s, shown)).toBe("途中までと残り https://example.com/");
  });

  it("応答がなければ画面から読む。ログイン前の画面でも読める", () => {
    expect(press(new PostStore(), shown)).toBe("画面の本文");
    expect(press(new PostStore(), '<div dir="auto" lang="ja"><span>画面の本文</span></div>')).toBe("画面の本文");
  });

  it("本文のない投稿では、引用された投稿の本文を返さない", () => {
    expect(press(new PostStore(), `<div role="link">${shown}</div>`)).toBeNull();
    expect(press(new PostStore(), `<div><article>${shown}</article></div>`)).toBeNull();
  });

  it("投稿の外では null", () => {
    document.body.innerHTML = shown;
    at(document.querySelector("div"));
    expect(textAt(document, new PostStore(), 1, 1)).toBeNull();
  });
});

describe("thumbAt", () => {
  const thumb = (inner: string): string | null => {
    document.body.innerHTML = article("u", "1", `<p id="t">x</p><img src="https://pbs.twimg.com/profile_images/1/a.jpg">${inner}`);
    at(document.getElementById("t"));
    return thumbAt(document, new PostStore(), 1, 1);
  };

  it("画面に出ている 1 枚目の画像。アイコンと引用の画像は数えない", () => {
    const quote = `<div role="link">${photoHtml("QQQ")}</div>`;
    expect(thumb(quote + photoHtml("AAA") + photoHtml("BBB"))).toBe("https://pbs.twimg.com/media/AAA?format=jpg&name=small");
    expect(thumb(quote)).toBeNull();
  });

  it("動画は表紙", () => {
    const poster = "https://pbs.twimg.com/amplify_video_thumb/1/img/a.jpg";
    expect(thumb(`<div data-testid="videoPlayer"><video poster="${poster}" src="blob:https://x.com/1"></video></div>`)).toBe(poster);
  });
});

describe("refresh", () => {
  beforeEach(() => {
    document.body.innerHTML = "";
    layout();
  });
  afterEach(() => vi.unstubAllGlobals());

  it("ピルがなければ 0、refresh は reload", () => {
    expect(refresh(document, false)).toBe("reload");
  });

  it("refresh で押す", () => {
    document.body.innerHTML = '<div role="button"><span data-testid="pillLabel">12 件のポストを表示</span></div>';
    let clicked = 0;
    document.querySelector("div")!.addEventListener("click", () => clicked++);
    expect(refresh(document, false)).toBe("done");
    expect(clicked).toBe(1);
  });

  it("見えていない部品は新着とみなさず、押さずに reload", () => {
    document.body.innerHTML = '<div role="button">新しいポストを表示</div>';
    const pill = document.querySelector("div")!;
    pill.addEventListener("click", () => { throw new Error("押してはいけない"); });
    layout({ top: -80 });
    expect(refresh(document, false)).toBe("reload");
    layout({ top: 60, visible: false });
    expect(refresh(document, false)).toBe("reload");
  });

  it("読んでいる途中は busy で、部品も押さない。先頭に戻れば更新する", () => {
    document.body.innerHTML = '<div role="button">3 件のポストを表示</div>';
    vi.stubGlobal("scrollY", 2000);
    expect(refresh(document, false)).toBe("busy");
    vi.stubGlobal("scrollY", 0);
    expect(refresh(document, false)).toBe("done");
  });

  it("投稿や画像を開いている間は busy で、部品も押さない", () => {
    document.body.innerHTML = '<div role="button">3 件のポストを表示</div>';
    document.querySelector("div")!.addEventListener("click", () => { throw new Error("押してはいけない"); });
    expect(refresh(document, true)).toBe("busy");
  });

  it("書きかけの文があれば再読み込みせず busy。空の入力欄は気にしない", () => {
    document.body.innerHTML = '<div contenteditable="true">\n</div><textarea></textarea>';
    expect(refresh(document, false)).toBe("reload");
    document.querySelector("div")!.textContent = "書きかけ";
    expect(refresh(document, false)).toBe("busy");
    document.querySelector("div")!.textContent = "";
    document.querySelector("textarea")!.value = "返信";
    expect(refresh(document, false)).toBe("busy");
  });

  it("押しても残っている部品は、次は押さずに reload。新しい部品はまた押す", () => {
    document.body.innerHTML = '<div role="button">新しいポストを表示</div>';
    let clicked = 0;
    document.querySelector("div")!.addEventListener("click", () => clicked++);
    expect(refresh(document, false)).toBe("done");
    expect(refresh(document, false)).toBe("reload");
    expect(clicked).toBe(1);
    document.body.innerHTML = '<div role="button">3 件のポストを表示</div>';
    expect(refresh(document, false)).toBe("done");
  });

  it("英語の文言の部品も押す", () => {
    document.body.innerHTML = '<div role="button">Show 1,204 posts</div>';
    expect(refresh(document, false)).toBe("done");
  });
});

describe("右クリックの取り返し", () => {
  it("サイトのリスナーに右ボタンのイベントが届かず、左ボタンは届く", () => {
    takeBackRightClick(window);
    const seen: string[] = [];
    for (const t of ["contextmenu", "mousedown", "pointerdown", "mouseup", "pointerup"]) {
      document.addEventListener(t, (e) => seen.push(`${t}:${(e as MouseEvent).button}`), true);
    }
    const fire = (type: string, button: number) =>
      document.body.dispatchEvent(new MouseEvent(type, { bubbles: true, button }));
    fire("contextmenu", 2);
    fire("mousedown", 2);
    fire("mouseup", 2);
    fire("mousedown", 0);
    expect(seen).toEqual(["mousedown:0"]);
  });
});

describe("hookNetwork", () => {
  it("fetch の GraphQL 応答を取り込み、応答はそのまま返す", async () => {
    const store = new PostStore();
    const body = wrap(tweet("11", [photo("FFF")]));
    const fakeWin = {
      location: window.location,
      fetch: async () => new Response(body),
      XMLHttpRequest: window.XMLHttpRequest,
    } as unknown as Window & typeof globalThis;
    hookNetwork(fakeWin, store, new HomeLists(window));
    const res = await fakeWin.fetch("https://x.com/i/api/graphql/abc/HomeTimeline");
    expect(await res.text()).toBe(body);
    await new Promise((r) => setTimeout(r, 0));
    expect(store.get("11")).toHaveLength(1);
    await fakeWin.fetch("https://x.com/i/api/1.1/other.json");
    expect(store.size).toBe(1);
  });
});


describe("nameAt", () => {
  const user = (name: string, id: string) =>
    `<div data-testid="User-Name"><a role="link" href="/${id}"><span>${name}</span></a><a role="link" href="/${id}"><span>@${id}</span></a></div>`;
  const nameIn = (html: string): string | null => {
    document.body.innerHTML = html;
    at(document.getElementById("t"));
    return nameAt(document, new PostStore(), 1, 1);
  };

  it("投稿者の表示名。絵文字は文字にし、引用された投稿の名前は使わない", () => {
    const quote = `<div role="link">${user("引用の人", "other")}</div>`;
    expect(nameIn(article("sample", "1", user('さんぷる<img alt="🎨">  太郎', "sample") + quote + `<p id="t">t</p>`))).toBe("さんぷる🎨 太郎");
    expect(nameIn(article("sample", "1", quote + `<p id="t">t</p>`))).toBeNull();
  });

  it("名前の場所に ID しかなければ null", () => {
    expect(nameIn(article("sample", "1", `<div data-testid="User-Name"><a href="/sample">@sample</a></div><p id="t">t</p>`))).toBeNull();
  });
});
