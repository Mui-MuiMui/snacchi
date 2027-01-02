import { useState } from "react";
import type { Column } from "../bindings/Column";
import type { SharedProfile } from "../bindings/SharedProfile";
import type { SiteId } from "../bindings/SiteId";
import { SITE_MONO } from "../theme";

/** URL を指定したカラムは、どれも同じマークにならないように、ホストの頭文字を出す */
function mono(site: SiteId, home: string | undefined): string | undefined {
  const host = home && new URL(home).hostname.replace(/^www\./, "");
  return host ? host.charAt(0).toUpperCase() : SITE_MONO[site];
}

/** サイトの丸いマーク。色はトークンの `--site-*` */
export function SiteMark({ site, home, size }: { site: SiteId; home?: string; size: number }) {
  return (
    <span className="site-mark" data-site={site} style={{ width: size, height: size, fontSize: Math.round(size * 0.46) }}>
      {mono(site, home)}
    </span>
  );
}

/** カラムのアイコン。利用者が選んだ画像があればそれを、なければサイトのマークを出す */
export function ColumnMark({ column, size }: { column: Pick<Column, "site" | "icon" | "home">; size: number }) {
  const [broken, setBroken] = useState<string>();
  if (column.icon && column.icon !== broken) return <img className="column-icon" src={column.icon} alt="" width={size} height={size} draggable={false} onError={() => setBroken(column.icon)} />;
  return <SiteMark site={column.site} home={column.home} size={size} />;
}

/** プロファイルのアイコン。カラムで選んだものと同じ */
export function ProfileMark({ profile: { site, icon, url }, size }: { profile: SharedProfile; size: number }) {
  return <ColumnMark column={{ site, icon, home: url }} size={size} />;
}
