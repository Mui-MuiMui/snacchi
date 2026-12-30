import { useEffect, useRef, useState } from "react";
import type { LaterList } from "../bindings/LaterList";
import type { SiteId } from "../bindings/SiteId";
import type { TagEdit } from "../bindings/TagEdit";
import { tr } from "../lang";
import { filterPosts, keepOrder, needleOf } from "../laterFilter";
import { SITES, siteName } from "../theme";
import { useOverlay } from "../state/useOverlay";
import { IconSearch } from "./Icons";
import { LaterCard } from "./later/LaterCard";
import { TagBar } from "./later/TagBar";
import { TagEditor } from "./later/TagEditor";
import { SiteMark } from "./SiteMark";
import "./later/later.css";

/** 「すべて含む / どれかを含む」は、端末ごとに覚える */
const ANY_KEY = "snacchi.later.any";

type Props = { list: LaterList; onOpen: (url: string) => void; onRemove: (url: string) => void; onEdit: (edit: TagEdit) => void; onClose: () => void };

/** 「あとで見る」に入れた投稿の一覧。カラムの場所に全面で出すので、サイトのページは隠す */
export function ReadLaterView({ list, onOpen, onRemove, onEdit, onClose }: Props) {
  useOverlay(true);
  const { posts, manual } = list;
  const [picked, setPicked] = useState<SiteId | null>(null);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<string[]>([]);
  const [untagged, setUntagged] = useState(false);
  const [any, setAny] = useState(() => localStorage.getItem(ANY_KEY) === "1");
  /** タグの付け外しを出している投稿 */
  const [picking, setPicking] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const editButton = useRef<HTMLButtonElement>(null);
  const wasEditing = useRef(false);
  useEffect(() => {
    if (wasEditing.current && !editing) editButton.current?.focus();
    wasEditing.current = editing;
  }, [editing]);

  // 開いている間は、タグの並びを動かさない（並べ方の切り替えと、手で動かしたときを除く）
  const latest = list.tags.map((t) => t.id);
  const [shown, setShown] = useState({ manual, ids: latest });
  const ids = shown.manual === manual ? keepOrder(shown.ids, latest) : latest;
  if (shown.manual !== manual || ids.join() !== shown.ids.join()) setShown({ manual, ids });
  const tags = ids.map((id) => list.tags.find((t) => t.id === id)!);

  const chosen = selected.filter((id) => ids.includes(id));
  const sites = SITES.filter((s) => posts.some((p) => p.site === s));
  // 絞り込んだ SNS の投稿をすべて削除したら、全部に戻す
  const site = (sites.length > 1 && sites.find((s) => s === picked)) || null;
  const noTags = tags.length === 0;
  const found = filterPosts(posts, tags, { query, tags: chosen, any, untagged: untagged && !noTags, site });
  const visible = posts.filter((p) => p.url === picking || found.includes(p));
  const counts = new Map(tags.map((t) => [t.id, posts.filter((p) => p.tags.includes(t.id)).length]));
  const date = new Intl.DateTimeFormat(document.documentElement.lang, { dateStyle: "medium" });

  // 絞り込みを変えたら、付け外しは閉じる
  const narrow = <T,>(set: (value: T) => void) => (value: T) => { setPicking(null); set(value); };
  const search = narrow(setQuery);
  const tagsTo = narrow((next: { selected: string[]; untagged: boolean }) => { setSelected(next.selected); setUntagged(next.untagged); });
  const match = narrow((next: boolean) => { setAny(next); localStorage.setItem(ANY_KEY, next ? "1" : "0"); });

  const title = editing ? tr("タグの編集", "Edit tags") : tr("あとで見る", "Saved for later");
  return (
    <main className="settings" aria-label={title}>
      <div className="settings-head later-head">
        <h1>{title}</h1>
        {!editing && posts.length > 0 && (
          <label className="later-search">
            <IconSearch />
            <input type="search" value={query} placeholder={tr("検索", "Search")} aria-label={tr("検索", "Search")} onChange={(e) => search(e.target.value)} />
          </label>
        )}
        <span className="spacer" />
        {editing
          ? <button type="button" className="primary" onClick={() => setEditing(false)} autoFocus>{tr("完了", "Done")}</button>
          : <button type="button" className="secondary" onClick={onClose}>{tr("閉じる", "Close")}</button>}
      </div>
      {editing ? (
        <TagEditor
          tags={tags} counts={counts} manual={manual} onEdit={onEdit}
          onSort={(next) => onEdit({ type: "set_sort", manual: next, shown: ids })}
          onReorder={(order) => { setShown({ manual, ids: order }); onEdit({ type: "reorder", order }); }}
        />
      ) : (
        <>
          {posts.length === 0 && <p className="hint">{tr("投稿を右クリックして「snacchi: あとで見る」を選ぶと、ここに追加されます", "Right-click a post and choose “snacchi: Save for later” to add it here.")}</p>}
          {!noTags && (
            <TagBar
              tags={tags} counts={counts} total={posts.length} untaggedCount={posts.filter((p) => p.tags.length === 0).length}
              selected={chosen} untagged={untagged} editRef={editButton} onEdit={() => { setPicking(null); setEditing(true); }}
              onAll={() => tagsTo({ selected: [], untagged: false })}
              onUntagged={() => tagsTo({ selected: [], untagged: !untagged })}
              onToggle={(id) => tagsTo({ selected: chosen.includes(id) ? chosen.filter((x) => x !== id) : [...chosen, id], untagged: false })}
            />
          )}
          {chosen.length > 1 && (
            <div className="segmented" role="radiogroup" aria-label={tr("選んだタグの条件", "How to match the selected tags")}>
              <button type="button" role="radio" aria-checked={!any} onClick={() => match(false)}>{tr("すべて含む", "All of these")}</button>
              <button type="button" role="radio" aria-checked={any} onClick={() => match(true)}>{tr("どれかを含む", "Any of these")}</button>
            </div>
          )}
          {sites.length > 1 && (
            <div className="later-filter" role="group" aria-label={tr("SNS で絞り込み", "Filter by site")}>
              <button type="button" aria-pressed={!site} onClick={() => narrow(setPicked)(null)}>{tr("すべて", "All")}</button>
              {sites.map((s) => (
                <button key={s} type="button" aria-pressed={s === site} onClick={() => narrow(setPicked)(s)}><SiteMark site={s} size={18} />{siteName(s)}</button>
              ))}
            </div>
          )}
          {posts.length > 0 && visible.length === 0 && <p className="hint" role="status">{tr("見つかりませんでした", "No matches")}</p>}
          <ul className="later-list">
            {visible.map((p) => (
              <LaterCard
                key={p.url} post={p} tags={tags} query={needleOf(query)} date={date} picking={picking === p.url}
                onPick={(open) => setPicking(open ? p.url : null)} onOpen={() => onOpen(p.url)} onRemove={() => onRemove(p.url)} onEdit={onEdit}
              />
            ))}
          </ul>
        </>
      )}
    </main>
  );
}
