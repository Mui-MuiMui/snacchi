import type { Shortcut } from "../bindings/Shortcut";

/** 割り当ては `site_host/keys.rs` */
const KEYS: Record<Shortcut["type"], { keys: string[][]; label: string }> = {
  column: { keys: [["Ctrl", "1〜9"]], label: "左から 1〜9 番目のカラムに移動" },
  next_column: { keys: [["Ctrl", "Tab"]], label: "右のカラムに移動" },
  previous_column: { keys: [["Ctrl", "Shift", "Tab"]], label: "左のカラムに移動" },
  reload: { keys: [["Ctrl", "R"], ["F5"]], label: "選択中のカラムを再読み込み" },
  add_column: { keys: [["Ctrl", "T"]], label: "カラムを追加" },
  next_set: { keys: [["Ctrl", "PageDown"]], label: "右のセットに切り替え" },
  previous_set: { keys: [["Ctrl", "PageUp"]], label: "左のセットに切り替え" },
  settings: { keys: [["Ctrl", ","]], label: "設定を開く・閉じる" },
};

/** 設定の「キーボードショートカット」 */
export function ShortcutsSection() {
  return (
    <section aria-labelledby="s-keys">
      <h2 id="s-keys">キーボードショートカット</h2>
      <dl className="shortcuts">
        {Object.entries(KEYS).map(([type, { keys, label }]) => (
          <div key={type}>
            <dt>{label}</dt>
            <dd>{keys.map((combo, i) => <span key={combo.join()}>{i > 0 && " / "}{combo.map((k, j) => <span key={k}>{j > 0 && " + "}<kbd>{k}</kbd></span>)}</span>)}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}
