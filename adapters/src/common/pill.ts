let pressed: HTMLElement | null = null;

// 新着の部品を押して更新する。前回押した部品がまだ残っていれば、押しても効かなかったので再読み込みに任せる
export function pressPill(pill: HTMLElement | null): "done" | "reload" {
  if (!pill || pill === pressed) {
    pressed = null;
    return "reload";
  }
  pressed = pill;
  pill.click();
  return "done";
}
