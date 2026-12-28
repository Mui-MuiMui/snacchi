import { clicked, type LikeRule } from "../common/likes";
import { resolveFrom } from "./resolve";
import type { PostStore } from "./store";

// 付いたかどうかは、アイコンの形で見分ける（塗りつぶしのハートは線が 1 本、輪郭だけのハートは内側と外側の 2 本）。
// ボタンの aria-pressed は「いま押しているか」で、名前は表示の言語で変わる（2026-12-28、公開されているソースで確認）
const FILLED = /^M[^Mm]*$/;

export const likeRule = (doc: Document, store: PostStore): LikeRule => ({
  target: (e) => clicked(e, '[data-testid="likeBtn"]'),
  isLiked: (button) => FILLED.test(button.querySelector("svg path")?.getAttribute("d") ?? ""),
  post: (button) => resolveFrom(doc, store, button),
});
