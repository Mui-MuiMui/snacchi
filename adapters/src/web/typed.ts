import { isShown } from "../common/refresh";

// 打ち込んだ文字が残る入力欄。検索は、送ったあとも欄に残るので、打っている間だけ書きかけとみなす
const SEARCH = '[type="search"], [role="searchbox"], [enterkeyhint="search"], [inputmode="search"]';
const NOT_TEXT = new Set(["button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset", "submit"]);

// どんな作りか分からないページで、書きかけの文を見分ける。打ち込まれた欄を覚えておき、まだ文字が残っているかを見る。
// ページより先に入って window で受けるので、サイトが止めても、shadow DOM の中でも届く
export class Typed {
  private readonly fields = new Set<HTMLElement>();
  // 中を読めないもの（iframe と、閉じた shadow DOM）で、触ったもの
  private readonly opaque = new Set<HTMLElement>();

  constructor(private readonly win: Window & typeof globalThis) {
    win.addEventListener(
      "input",
      (e) => {
        const field = e.composedPath()[0];
        if (!(field instanceof win.HTMLElement)) return;
        if (isText(field)) this.fields.add(field);
        else if (field.localName.includes("-")) this.opaque.add(field);
      },
      { capture: true, passive: true },
    );
    // 埋め込みの枠（iframe）の中は見えない。入力先が移ったことだけが分かる
    win.addEventListener("blur", () => this.noteFrame());
  }

  private noteFrame(): void {
    const at = focused(this.win.document);
    if (at instanceof this.win.HTMLIFrameElement) this.opaque.add(at);
  }

  hasDraft(): boolean {
    for (const f of this.fields) if (!f.isConnected) this.fields.delete(f);
    // 戻ったときなどに、ブラウザが欄の中身を戻すことがある。このときは input が届かない
    const restored = Array.from(this.win.document.querySelectorAll("textarea")).filter((t) => t.value !== t.defaultValue && isShown(t));
    return [...this.fields, ...restored].some((f) => this.holdsText(f));
  }

  // 書きかけがないと言い切れないか。中を読めない枠に触っていたら、あるかもしれない
  mayHaveDraft(): boolean {
    this.noteFrame(); // 枠から枠へ直に移ったときは、blur が届かない
    for (const f of this.opaque) if (!f.isConnected) this.opaque.delete(f);
    return this.hasDraft() || Array.from(this.opaque).some(isShown);
  }

  private holdsText(f: HTMLElement): boolean {
    const { HTMLInputElement, HTMLTextAreaElement } = this.win;
    if ((f.matches(SEARCH) || f.closest('[role="search"]')) && focused(this.win.document) !== f) return false;
    const text = f instanceof HTMLInputElement || f instanceof HTMLTextAreaElement ? f.value : (f.textContent ?? "");
    return text.trim() !== "";
  }
}

// 文字を打ち込む欄か。select も input を出すが、文ではない
function isText(el: HTMLElement): boolean {
  if (el.localName === "input") return !NOT_TEXT.has((el as HTMLInputElement).type);
  return el.localName === "textarea" || el.closest("[contenteditable]") !== null;
}

function focused(doc: Document): Element | null {
  let at = doc.activeElement;
  while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement;
  return at;
}
