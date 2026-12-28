import { clicked, type LikeRule } from "../common/likes";
import { resolveFrom, resolveViewer } from "./resolve";
import type { PostStore } from "./store";

const LIKE = '[data-testid="like"]';

// いいねのボタンは、付くと data-testid が like から unlike に変わる
export function likeRule(doc: Document, store: PostStore): LikeRule {
  return {
    target: (e) => {
      const button = clicked(e, LIKE);
      if (button) return button.closest("article") ?? button.closest('[role="group"]');
      return e instanceof KeyboardEvent && isLikeKey(e) ? (doc.activeElement?.closest("article") ?? null) : null;
    },
    isLiked: (target) => target.querySelector('[data-testid="unlike"]') !== null,
    post: (target) => (target.closest("article") ? resolveFrom(doc, store, target, true) : resolveViewer(doc, store)),
  };
}

// X のキーボード操作。選んでいる投稿（article）に、L でいいねが付く
const isLikeKey = (e: KeyboardEvent): boolean =>
  e.key.toLowerCase() === "l" && !e.ctrlKey && !e.metaKey && !e.altKey && !e.isComposing &&
  !(e.target instanceof Element && e.target.closest('input, textarea, [contenteditable="true"]'));
