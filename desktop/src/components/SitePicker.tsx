import { useState, type ReactNode } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Profile } from "../bindings/Profile";
import type { SiteId } from "../bindings/SiteId";
import { tr } from "../lang";
import { siteName } from "../theme";
import { SiteMark } from "./SiteMark";

/** 前に選んだもの。アプリを閉じるまで覚えておく */
export type SiteChoice = { off: SiteId[]; columns: Partial<Record<SiteId, string>> };
export const NO_CHOICE: SiteChoice = { off: [], columns: {} };

type Row = { site: SiteId; mine: Column[]; picked: Column; on: boolean };

const urlOf = (c: Column, statuses: Record<string, ColumnStatus>) => statuses[c.id]?.url ?? c.url;

/** サイトと、サイトごとに 1 つのカラムを選ぶ。`prefer` は、選んだことがないときに優先するカラム */
export function useSiteChoice(columns: Column[], statuses: Record<string, ColumnStatus>, initial: SiteChoice, prefer: (url: string) => boolean = () => false) {
  const [choice, setChoice] = useState(initial);
  const rows: Row[] = [...new Set(columns.map((c) => c.site))].map((site) => {
    const mine = columns.filter((c) => c.site === site);
    const picked = mine.find((c) => c.id === choice.columns[site]) ?? mine.find((c) => prefer(urlOf(c, statuses))) ?? mine[0]!;
    return { site, mine, picked, on: !choice.off.includes(site) };
  });
  return {
    choice,
    rows,
    targets: rows.filter((r) => r.on).map((r) => r.picked.id),
    toggle: (site: SiteId, on: boolean) => setChoice((c) => ({ ...c, off: on ? c.off.filter((s) => s !== site) : [...c.off, site] })),
    pick: (site: SiteId, id: string) => setChoice((c) => ({ ...c, columns: { ...c.columns, [site]: id } })),
  };
}

type Props = {
  choice: ReturnType<typeof useSiteChoice>;
  profiles: Profile[];
  statuses: Record<string, ColumnStatus>;
  /** サイト名の右に出すもの */
  detail?: (site: SiteId, picked: Column) => ReactNode;
};

export function SitePicker({ choice: { rows, toggle, pick }, profiles, statuses, detail }: Props) {
  return (
    <div className="radio-list">
      {rows.map(({ site, mine, picked, on }) => (
        <div key={site}>
          <label className="radio-row">
            <input type="checkbox" checked={on} onChange={(e) => toggle(site, e.target.checked)} />
            <SiteMark site={site} size={22} />
            <span>{siteName(site)}</span>
            {detail?.(site, picked)}
          </label>
          {on && mine.length > 1 && (
            <div className="site-columns" role="radiogroup" aria-label={tr(`${siteName(site)} のカラム`, `${siteName(site)} column`)}>
              {mine.map((c) => (
                <label key={c.id}>
                  <input type="radio" name={`column-${site}`} checked={c.id === picked.id} onChange={() => pick(site, c.id)} />
                  <span>{profiles.find((p) => p.id === c.profile)?.name}</span>
                  {/* 同じアカウントのカラムは名前で見分けられないので、いまのページを添える */}
                  {mine.filter((o) => o.profile === c.profile).length > 1 && <small>{urlOf(c, statuses).replace(/^https:\/\//, "").replace(/\/$/, "")}</small>}
                </label>
              ))}
            </div>
          )}
        </div>
      ))}
    </div>
  );
}
