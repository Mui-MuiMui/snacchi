// X と Bluesky は、ページが隠れていると、通知の数を取りに行かない（隠れたまま読み込むと、一度も取りに行かない）。
// 画面の外にあるカラムや、タスクトレイに残している間でも数えられるようにする
export function lookVisible(doc: Document): void {
  Object.defineProperty(doc, "visibilityState", { configurable: true, get: () => "visible" });
  Object.defineProperty(doc, "hidden", { configurable: true, get: () => false });
}
