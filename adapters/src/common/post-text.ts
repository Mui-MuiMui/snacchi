// 画面に出ている投稿の本文を、そのまま貼れる文字にする。中のボタン（「続きを読む」など）は本文ではない
export function textOf(root: Element | null | undefined): string | null {
  return (root && read(root).trim()) || null;
}

// 投稿者の表示名。改行や続く空白は 1 つの空白にする
export const nameOf = (text: string | null | undefined): string | null => text?.replace(/\s+/g, " ").trim() || null;

function read(node: Node): string {
  if (node.nodeType === 3) return node.nodeValue ?? "";
  if (node.nodeType !== 1) return "";
  const e = node as Element;
  if (e.tagName === "BR") return "\n";
  if (e.tagName === "IMG") return e.getAttribute("alt") ?? ""; // 絵文字
  if (e.tagName === "BUTTON") return "";
  const text = Array.from(e.childNodes, read).join("");
  // X は、短く見せているリンクに、隠した残りと「…」を付ける
  return e.tagName === "A" && /^https?:/.test(text) ? text.replace(/…$/, "") : text;
}
