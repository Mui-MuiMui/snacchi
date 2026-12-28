import { clicked, type LikeRule } from "../common/likes";
import { resolveFrom } from "./resolve";
import type { PostStore } from "./store";

export const likeRule = (doc: Document, store: PostStore, readPage: () => void): LikeRule => ({
  target: (e) => clicked(e, '[data-testid="like-button"]'),
  isLiked: (button) => button.querySelector('[data-testid="like-icon-active"]') !== null,
  post: (button) => {
    readPage();
    return resolveFrom(doc, store, button);
  },
});
