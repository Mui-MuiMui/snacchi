import type { Column } from "../bindings/Column";
import { SITE_MONO } from "../theme";

export function Sidebar({ columns }: { columns: Column[] }) {
  return (
    <nav className="sidebar" aria-label="サイドバー">
      <ul className="sidebar-columns">
        {columns.map((c) => (
          <li key={c.id}>
            <button className="sidebar-icon" type="button" data-site={c.site} aria-label={c.url}>
              {SITE_MONO[c.site]}
            </button>
          </li>
        ))}
      </ul>
      <div className="sidebar-actions">
        <button className="sidebar-button" type="button" aria-label="カラムを追加" title="カラムを追加">
          ＋
        </button>
        <button className="sidebar-button" type="button" aria-label="設定" title="設定">
          ⚙
        </button>
      </div>
    </nav>
  );
}
