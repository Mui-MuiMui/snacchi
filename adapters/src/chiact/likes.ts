import { clicked, type LikeRule } from "../common/likes";
import { POST, resolveFrom } from "./resolve";
import type { PostStore } from "./store";

const REACTION = "[data-stamp-id], [data-super-stamp-id]";

// Chiact には「いいね」のボタンがなく、リアクション（スタンプ）がその代わりになる。付いているものは aria-pressed="true"。
// 「＋」を押すと、投稿の外に開く一覧から選ぶ。選んだものは、投稿のリアクションの列に加わる
export const likeRule = (doc: Document, store: PostStore, readPage: () => void): LikeRule => ({
  target: (e) => {
    const button = clicked(e, "button");
    if (!button || !(button.matches(REACTION) || button.textContent?.trim() === "＋")) return null;
    // 投稿のページには、投稿を示す要素がない
    return button.closest(POST) ?? button.closest("main");
  },
  isLiked: (post) => Array.from(post.querySelectorAll(REACTION)).some((b) => b.getAttribute("aria-pressed") === "true"),
  post: (post) => {
    readPage();
    return resolveFrom(doc, store, post);
  },
});
