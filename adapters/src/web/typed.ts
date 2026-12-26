import { isShown } from "../common/refresh";

// 打ち込んだ文字が残る入力欄。検索は、送ったあとも欄に残るので、打っている間だけ書きかけとみなす
const SEARCH = '[type="search"], [role="searchbox"], [enterkeyhint="search"], [inputmode="search"]';
const NOT_TEXT = new Set(["button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset", "submit"]);

// どんな作りか分からないページで、書きかけの文を見分ける。打ち込まれた欄を覚えておき、まだ文字が残っているかを見る。
// ページより先に入って window で受けるので、サイトが止めても、shadow DOM の中でも届く
export class Typed {
  private readonly fields = new Set<HTMLElement>();
  private readonly frames = new Set<HTMLIFrameElement>();

  constructor(private readonly win: Window & typeof globalThis) {
    win.addEventListener(
      "input",
      (e) => {
        const field = e.composedPath()[0];
        if (field instanceof win.HTMLElement) this.fields.add(field);
      },
      { capture: true, passive: true },
    );
    // 埋め込みの枠（iframe）の中は見えない。入力先が移ったことだけが分かる
    win.addEventListener("blur", () => {
      const at = focused(win.document);
      if (at instanceof win.HTMLIFrameElement) this.frames.add(at);
    });
  }

  hasDraft(): boolean {
    for (const f of this.fields) if (!f.isConnected) this.fields.delete(f);
    return Array.from(this.fields).some((f) => this.holdsText(f));
  }

  // 書きかけがないと言い切れないか。中を読めない枠に触っていたら、あるかもしれない
  mayHaveDraft(): boolean {
    for (const f of this.frames) if (!f.isConnected) this.frames.delete(f);
    return this.hasDraft() || Array.from(this.frames).some(isShown);
  }

  private holdsText(f: HTMLElement): boolean {
    const { HTMLInputElement, HTMLTextAreaElement } = this.win;
    if (f instanceof HTMLInputElement && NOT_TEXT.has(f.type)) return false;
    if ((f.matches(SEARCH) || f.closest('[role="search"]')) && focused(this.win.document) !== f) return false;
    const text = f instanceof HTMLInputElement || f instanceof HTMLTextAreaElement ? f.value : (f.textContent ?? "");
    return text.trim() !== "";
  }
}

function focused(doc: Document): Element | null {
  let at = doc.activeElement;
  while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement;
  return at;
}
