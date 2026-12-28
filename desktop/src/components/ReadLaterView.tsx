import { useState } from "react";
import type { LaterPost } from "../bindings/LaterPost";
import type { SiteId } from "../bindings/SiteId";
import { displayUrl } from "../columnView";
import { tr } from "../lang";
import { SITES, siteName } from "../theme";
import { useOverlay } from "../state/useOverlay";
import { IconClose } from "./Icons";
import { SiteMark } from "./SiteMark";

/** 小さな画像の場所。Rust の `read_later::serve_thumb` が返す */
const thumbUrl = (name: string): string => new URL(name, "http://later.localhost/").href;

type Props = { posts: LaterPost[]; onOpen: (url: string) => void; onRemove: (url: string) => void; onClose: () => void };

/** 「あとで見る」に入れた投稿の一覧。カラムの場所に全面で出すので、サイトのページは隠す */
export function ReadLaterView({ posts, onOpen, onRemove, onClose }: Props) {
  useOverlay(true);
  const [picked, setPicked] = useState<SiteId | null>(null);
  const sites = SITES.filter((s) => posts.some((p) => p.site === s));
  // 絞り込んだ SNS の投稿をすべて削除したら、全部に戻す
  const site = sites.length > 1 && sites.find((s) => s === picked);
  const date = new Intl.DateTimeFormat(document.documentElement.lang, { dateStyle: "medium" });
  return (
    <main className="settings" aria-label={tr("あとで見る", "Saved for later")}>
      <div className="settings-head">
        <h1>{tr("あとで見る", "Saved for later")}</h1>
        <span className="spacer" />
        <button type="button" className="secondary" onClick={onClose}>{tr("閉じる", "Close")}</button>
      </div>
      {posts.length === 0 && <p className="hint">{tr("投稿を右クリックして「snacchi: あとで見る」を選ぶと、ここに追加されます", "Right-click a post and choose “snacchi: Save for later” to add it here.")}</p>}
      {sites.length > 1 && (
        <div className="later-filter" role="group" aria-label={tr("SNS で絞り込み", "Filter by site")}>
          <button type="button" aria-pressed={!site} onClick={() => setPicked(null)}>{tr("すべて", "All")}</button>
          {sites.map((s) => (
            <button key={s} type="button" aria-pressed={s === site} onClick={() => setPicked(s)}><SiteMark site={s} size={18} />{siteName(s)}</button>
          ))}
        </div>
      )}
      <ul className="later-list">
        {posts.filter((p) => !site || p.site === site).map((p) => {
          const name = p.account ? `@${p.account}` : displayUrl(p.url);
          return (
            <li key={p.url}>
              <button type="button" className="column-choice" onClick={() => onOpen(p.url)}>
                <SiteMark site={p.site} size={28} />
                <span className="column-choice-text">
                  <span>{name}</span>
                  {(p.text || p.account) && <small data-text={!!p.text}>{p.text ?? displayUrl(p.url)}</small>}
                </span>
                <span className="hint">{date.format(p.saved_at * 1000)}</span>
                {p.thumb && <img className="later-thumb" src={thumbUrl(p.thumb)} alt="" loading="lazy" />}
              </button>
              <button type="button" className="icon-button" onClick={() => onRemove(p.url)} aria-label={tr(`${name} を一覧から削除`, `Remove ${name} from the list`)} title={tr("一覧から削除", "Remove from list")}><IconClose /></button>
            </li>
          );
        })}
      </ul>
    </main>
  );
}
