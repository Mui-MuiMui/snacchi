import type { SiteId } from "../bindings/SiteId";
import { SITE_MONO } from "../theme";

/** サイトの丸いマーク。色はトークンの `--site-*` */
export function SiteMark({ site, size }: { site: SiteId; size: number }) {
  return (
    <span className="site-mark" data-site={site} style={{ width: size, height: size, fontSize: Math.round(size * 0.46) }}>
      {SITE_MONO[site]}
    </span>
  );
}
