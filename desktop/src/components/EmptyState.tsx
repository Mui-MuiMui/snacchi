import type { SiteId } from "../bindings/SiteId";
import { tr } from "../lang";
import { siteName } from "../theme";
import { SiteMark } from "./SiteMark";

const SITES: SiteId[] = ["x", "bluesky", "pommu", "chiact", "mixi2", "crepu", "web"];

/** カラムが 1 つもないとき（初回起動や、空のセット）。サイトを選ぶと、カラムの追加ダイアログへ進む */
export function EmptyState({ onPick, onReuse }: { onPick: (site: SiteId) => void; onReuse?: () => void }) {
  return (
    <div className="empty-state">
      <h1>{tr("見たいサイトを追加", "Add a site")}</h1>
      <div className="empty-sites">
        {SITES.map((s) => (
          <button key={s} type="button" className="site-row" onClick={() => onPick(s)}>
            <SiteMark site={s} size={20} />{siteName(s)}
          </button>
        ))}
      </div>
      {onReuse && <button type="button" className="secondary" onClick={onReuse}>{tr("登録済みから選ぶ", "Choose existing")}</button>}
    </div>
  );
}
