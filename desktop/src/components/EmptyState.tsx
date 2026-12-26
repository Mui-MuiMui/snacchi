import type { SiteId } from "../bindings/SiteId";
import { SITE_NAME } from "../theme";
import { SiteMark } from "./SiteMark";

const SITES: SiteId[] = ["x", "bluesky", "pommu", "chiact", "mixi2", "crepu", "web"];

/** 初回起動（カラムが 1 つもない）。サイトを選ぶと、カラムの追加ダイアログへ進む */
export function EmptyState({ onPick }: { onPick: (site: SiteId) => void }) {
  return (
    <div className="empty-state">
      <h1>見たいサイトを追加</h1>
      <div className="empty-sites">
        {SITES.map((s) => (
          <button key={s} type="button" className="site-row" onClick={() => onPick(s)}>
            <SiteMark site={s} size={20} />{SITE_NAME[s]}
          </button>
        ))}
      </div>
    </div>
  );
}
