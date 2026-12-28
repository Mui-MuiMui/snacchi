import type { LaterPost } from "../bindings/LaterPost";
import { displayUrl } from "../columnView";
import { tr } from "../lang";
import { useOverlay } from "../state/useOverlay";
import { IconClose } from "./Icons";
import { SiteMark } from "./SiteMark";

type Props = { posts: LaterPost[]; onOpen: (url: string) => void; onRemove: (url: string) => void; onClose: () => void };

/** 「あとで見る」に入れた投稿の一覧。カラムの場所に全面で出すので、サイトのページは隠す */
export function ReadLaterView({ posts, onOpen, onRemove, onClose }: Props) {
  useOverlay(true);
  const date = new Intl.DateTimeFormat(document.documentElement.lang, { dateStyle: "medium" });
  return (
    <main className="settings" aria-label={tr("あとで見る", "Saved for later")}>
      <div className="settings-head">
        <h1>{tr("あとで見る", "Saved for later")}</h1>
        <span className="spacer" />
        <button type="button" className="secondary" onClick={onClose}>{tr("閉じる", "Close")}</button>
      </div>
      {posts.length === 0 && <p className="hint">{tr("投稿を右クリックして「snacchi: あとで見る」を選ぶと、ここに追加されます", "Right-click a post and choose “snacchi: Save for later” to add it here.")}</p>}
      <ul className="later-list">
        {posts.map((p) => {
          const name = p.account ? `@${p.account}` : displayUrl(p.url);
          return (
            <li key={p.url}>
              <button type="button" className="column-choice" onClick={() => onOpen(p.url)}>
                <SiteMark site={p.site} size={28} />
                <span className="column-choice-text">
                  <span>{name}</span>
                  {p.account && <small>{displayUrl(p.url)}</small>}
                </span>
                <span className="hint">{date.format(p.saved_at * 1000)}</span>
              </button>
              <button type="button" className="icon-button" onClick={() => onRemove(p.url)} aria-label={tr(`${name} を一覧から削除`, `Remove ${name} from the list`)} title={tr("一覧から削除", "Remove from list")}><IconClose /></button>
            </li>
          );
        })}
      </ul>
    </main>
  );
}
