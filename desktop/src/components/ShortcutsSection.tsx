import type { Shortcut } from "../bindings/Shortcut";
import { tr } from "../lang";
import { IconKeyboard } from "./Icons";

/** 割り当ては `site_host/keys.rs` */
const shortcuts = (): Record<Shortcut["type"], { keys: string[][]; label: string }> => ({
  column: { keys: [["Ctrl", tr("1〜9", "1–9")]], label: tr("左から 1〜9 番目のカラムに移動", "Go to column 1–9") },
  next_column: { keys: [["Ctrl", "Tab"]], label: tr("右のカラムに移動", "Next column") },
  previous_column: { keys: [["Ctrl", "Shift", "Tab"]], label: tr("左のカラムに移動", "Previous column") },
  reload: { keys: [["Ctrl", "R"], ["F5"]], label: tr("選択中のカラムを再読み込み", "Reload the selected column") },
  add_column: { keys: [["Ctrl", "T"]], label: tr("カラムを追加", "Add column") },
  next_set: { keys: [["Ctrl", "PageDown"]], label: tr("右のセットに切り替え", "Next set") },
  previous_set: { keys: [["Ctrl", "PageUp"]], label: tr("左のセットに切り替え", "Previous set") },
  settings: { keys: [["Ctrl", ","]], label: tr("設定を開く・閉じる", "Open or close settings") },
});

/** 設定の「キーボードショートカット」 */
export function ShortcutsSection() {
  return (
    <section aria-labelledby="s-keys">
      <h2 id="s-keys"><IconKeyboard />{tr("キーボードショートカット", "Keyboard shortcuts")}</h2>
      <dl className="shortcuts">
        {Object.entries(shortcuts()).map(([type, { keys, label }]) => (
          <div key={type}>
            <dt>{label}</dt>
            <dd>{keys.map((combo, i) => <span key={combo.join()}>{i > 0 && " / "}{combo.map((k, j) => <span key={k}>{j > 0 && " + "}<kbd>{k}</kbd></span>)}</span>)}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}
