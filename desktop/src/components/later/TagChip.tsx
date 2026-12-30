import type { CSSProperties } from "react";
import type { LaterTag } from "../../bindings/LaterTag";
import { splitMatches } from "../../laterFilter";

/** タグの色を `--tag` に入れる。色なしは入れない（later.css が無地にする） */
export const tagStyle = (tag: LaterTag): CSSProperties | undefined =>
  tag.color ? ({ "--tag": `var(--tag-${tag.color})` } as CSSProperties) : undefined;

/** 検索に一致した部分に下線を引く */
export function Marked({ text, query }: { text: string; query: string }) {
  return <>{splitMatches(text, query).map((part, i) => (i % 2 ? <mark key={i}>{part}</mark> : part))}</>;
}
