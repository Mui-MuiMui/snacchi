// @vitest-environment-options {"url":"https://x.com/home"}
import { beforeEach, describe, expect, it } from "vitest";
import { likeRule } from "./likes";
import { PostStore } from "./store";

// X の構造をまねた HTML
const photo = (id: string) => `<div data-testid="tweetPhoto"><img src="https://pbs.twimg.com/media/${id}?format=jpg&name=small"></div>`;
const bar = `<div role="group"><button data-testid="reply"></button><button data-testid="like"><svg></svg></button></div>`;
const article = (inner: string) => `<article tabindex="0"><a href="/alice/status/1"><time></time></a>${inner}${bar}</article>`;
const own = (id: string) => `<a role="link" href="/alice/status/1/photo/1">${photo(id)}</a>`;
const quote = `<div role="link" tabindex="0"><time></time>${photo("QUOTED")}</div>`;

const like = (): HTMLElement => document.querySelector<HTMLElement>('[data-testid="like"]')!;
const fired = (el: Element, e: Event): Event => {
  el.dispatchEvent(e);
  return e;
};
const click = (el: Element): Event => fired(el, new MouseEvent("click", { bubbles: true }));

describe("X のいいね", () => {
  let store: PostStore;
  let rule: ReturnType<typeof likeRule>;
  beforeEach(() => {
    window.history.pushState({}, "", "/home");
    store = new PostStore();
    rule = likeRule(document, store);
  });
  const mediaOf = (target: Element) => {
    const r = rule.post(target);
    return r.ok ? r.post.media.map((m) => m.mediaId) : r.reason;
  };

  it("ボタンの中のアイコンを押しても投稿が決まり、unlike に変わったら付いたとみなす", () => {
    document.body.innerHTML = article(own("AAA") + own("BBB"));
    const target = rule.target(click(like().firstElementChild!))!;
    expect(target.tagName).toBe("ARTICLE");
    expect(rule.isLiked(target)).toBe(false);
    expect(mediaOf(target)).toEqual(["AAA", "BBB"]);
    like().dataset.testid = "unlike";
    expect(rule.isLiked(target)).toBe(true);
  });

  it("ほかのボタンと、いいねの取り消しは数えない", () => {
    document.body.innerHTML = article(own("AAA"));
    expect(rule.target(click(document.querySelector('[data-testid="reply"]')!))).toBeNull();
    like().dataset.testid = "unlike";
    expect(rule.target(click(document.querySelector('[data-testid="unlike"]')!))).toBeNull();
  });

  it("引用された投稿の画像は含めない", () => {
    document.body.innerHTML = article(quote);
    expect(mediaOf(document.querySelector("article")!)).toEqual([]);
    document.body.innerHTML = article(own("AAA") + quote);
    expect(mediaOf(document.querySelector("article")!)).toEqual(["AAA"]);
  });

  it("画像を大きく開いた画面では、URL の投稿のメディアを、受け取った応答から読む", () => {
    window.history.pushState({}, "", "/alice/status/1/photo/1");
    document.body.innerHTML = `<div role="dialog">${bar}</div>`;
    const target = rule.target(click(like()))!;
    expect(mediaOf(target)).toBe("data_missing");
    const media = [{ type: "photo", media_url_https: "https://pbs.twimg.com/media/AAA.jpg" }];
    store.ingest(JSON.stringify({ rest_id: "1", legacy: { extended_entities: { media } } }));
    expect(mediaOf(target)).toEqual(["AAA"]);
  });

  it("選んでいる投稿で L を押したときも分かる。文字の入力と、ほかの組み合わせは数えない", () => {
    document.body.innerHTML = article(own("AAA")) + "<textarea></textarea>";
    const post = document.querySelector("article")!;
    post.focus();
    const key = (el: Element, init: KeyboardEventInit) => rule.target(fired(el, new KeyboardEvent("keydown", { bubbles: true, ...init })));
    expect(key(post, { key: "l" })).toBe(post);
    expect(key(post, { key: "l", ctrlKey: true })).toBeNull();
    expect(key(post, { key: "k" })).toBeNull();
    expect(key(document.querySelector("textarea")!, { key: "l" })).toBeNull();
  });
});
