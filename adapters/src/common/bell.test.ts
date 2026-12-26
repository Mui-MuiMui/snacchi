import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Bell } from "./bell";

describe("Bell", () => {
  const link = (badge: string, label = "通知") => (document.body.innerHTML = `<a href="/notifications" aria-label="${label}"><svg></svg>${badge}</a>`);
  let now = 0;
  beforeEach(() => {
    now = 30_000;
    vi.spyOn(performance, "now").mockImplementation(() => now);
    window.history.pushState({}, "", "/home");
  });
  afterEach(() => vi.restoreAllMocks());

  it("「通知」のリンクに付いた数字を読む", () => {
    const b = new Bell(window);
    link("<span>3</span>", "通知（未読の通知3件）");
    expect(b.count()).toBe(3);
    link("", "Notifications (1,204 unread notifications)");
    expect(b.count()).toBe(1204);
    link("30+");
    expect(b.count()).toBe(30);
  });

  it("読み込んだ直後の数字なしと、リンクがないときは、まだ分からない。一度付いた数字が消えれば 0", () => {
    const b = new Bell(window);
    now = 5_000;
    link("");
    expect(b.count()).toBeNull();
    link("2");
    expect(b.count()).toBe(2);
    link("");
    expect(b.count()).toBe(0);
    document.body.innerHTML = '<a href="/notifications/mentions">9</a>';
    expect(b.count()).toBeNull();
    now = 30_000;
    link("");
    expect(new Bell(window).count()).toBe(0);
  });

  it("通知を開いたら、数字が残っていても 0。あとから変わった数字は新しい分", () => {
    const b = new Bell(window);
    link("2");
    expect(b.count()).toBe(2);
    window.history.pushState({}, "", "/notifications");
    expect(b.count()).toBe(0);
    window.history.pushState({}, "", "/home");
    expect(b.count()).toBe(0);
    link("3");
    expect(b.count()).toBe(3);
    link("");
    expect(b.count()).toBe(0);
    link("2");
    expect(b.count()).toBe(2);
  });

  it("通知のページを読み込み直しただけでは、読んだことにしない", () => {
    window.history.pushState({}, "", "/notifications");
    const b = new Bell(window);
    link("1");
    expect(b.count()).toBe(1);
  });
});
