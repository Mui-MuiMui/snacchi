import { clicked, type LikeRule } from "../common/likes";
import type { ResolveResult } from "../protocol";

// Misskey の「いいね」はリアクション。「＋」を押すと、ノートの外に開く一覧から選ぶ。ほかの人が付けたものを押しても付く。
// 付いているかは、ボタンの列の「＋」が「－」に変わることで分かる。「いいね」だけを受け付けるノートでは、ハートが塗りつぶしになる
// （2026-12-29、公開されているソースで確認）
const ADD = "i.ti-plus, i.ti-heart";
const DONE = "footer button i.ti-minus, footer button i.ti-heart-filled";

export const likeRule = (post: (target: Element) => ResolveResult): LikeRule => ({
  target: (e) => {
    const button = clicked(e, "button");
    const reaction = button?.querySelector("img[alt]") && !button.querySelector("i");
    return button && (button.querySelector(ADD) || reaction) ? button.closest("article") : null;
  },
  isLiked: (note) => note.querySelector(DONE) !== null,
  post,
});
