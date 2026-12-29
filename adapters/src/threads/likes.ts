import { clicked, type LikeRule } from "../common/likes";
import { BOX, ownIn, resolveFrom } from "./resolve";
import type { PostStore } from "./store";

// ハートの形で見分ける。塗りつぶしは線が 1 本、輪郭だけのものは外側と内側の 2 本で、外側はどちらも同じ
// （2026-12-29、サイトのスクリプトに入っているアイコンで確認）。名前は表示の言語で変わる
const HEART = '[role="button"] svg path[d^="M16.5 2c-1.666"]';
const FILLED = /^M[^Mm]*$/;

export const likeRule = (doc: Document, store: PostStore): LikeRule => ({
  target: (e) => {
    const button = clicked(e, '[role="button"]');
    return button?.querySelector('path[d^="M16.5 2c-1.666"]') ? button.closest(BOX) : null;
  },
  isLiked: (post) => FILLED.test(ownIn(post, HEART)[0]?.getAttribute("d") ?? ""),
  post: (post) => resolveFrom(doc, store, post),
});
