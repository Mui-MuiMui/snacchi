// サイトが右クリックを横取りして自前のメニューを出すと、WebView2 は ContextMenuRequested を出さない。
// アダプタはサイトのスクリプトより先に動くので、window の capture 段階で右ボタンのイベントを止めれば
// サイトの処理に届かず、ブラウザ標準のメニューが戻る（docs/architecture.md §3）。
const EVENTS = ["contextmenu", "pointerdown", "mousedown", "pointerup", "mouseup"] as const;

function isRightClick(e: Event): boolean {
  return e.type === "contextmenu" || (e as MouseEvent).button === 2;
}

export function takeBackRightClick(win: Window): void {
  const stop = (e: Event): void => {
    if (isRightClick(e)) e.stopImmediatePropagation();
  };
  for (const type of EVENTS) win.addEventListener(type, stop, true);
}
