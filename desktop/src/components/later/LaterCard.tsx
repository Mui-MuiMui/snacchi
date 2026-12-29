import { useEffect, useRef } from "react";
import type { LaterPost } from "../../bindings/LaterPost";
import type { LaterTag } from "../../bindings/LaterTag";
import type { TagEdit } from "../../bindings/TagEdit";
import { displayUrl } from "../../columnView";
import { tr } from "../../lang";
import { IconClose } from "../Icons";
import { SiteMark } from "../SiteMark";
import { Marked, tagStyle } from "./TagChip";
import { TagForm } from "./TagForm";

/** 小さな画像の場所。Rust の `read_later::serve_thumb` が返す */
const thumbUrl = (name: string): string => new URL(name, "http://later.localhost/").href;

type Props = {
  post: LaterPost;
  /** 全部のタグ。画面に出す順 */
  tags: LaterTag[];
  query: string;
  date: Intl.DateTimeFormat;
  /** タグの付け外しを出している */
  picking: boolean;
  onPick: (open: boolean) => void;
  onOpen: () => void;
  onRemove: () => void;
  onEdit: (edit: TagEdit) => void;
};

export function LaterCard({ post, tags, query, date, picking, onPick, onOpen, onRemove, onEdit }: Props) {
  const account = post.account && `@${post.account}`;
  const title = post.name ?? account ?? displayUrl(post.url);
  const detail = post.text ?? (post.account ? displayUrl(post.url) : null);
  const toggle = useRef<HTMLButtonElement>(null);
  const picker = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (picking) picker.current?.querySelector<HTMLElement>("button, input")?.focus();
  }, [picking]);
  const close = () => {
    onPick(false);
    toggle.current?.focus();
  };

  return (
    <li className="later-item">
      <button type="button" className="later-card" onClick={onOpen}>
        <span className="later-body">
          <span className="later-name">
            <SiteMark site={post.site} size={22} />
            <span className="later-title"><Marked text={title} query={query} /></span>
            {post.name && account && <small className="later-id"><Marked text={account} query={query} /></small>}
          </span>
          {detail && <small data-text={!!post.text} data-whole={(!!query && post.text?.toLowerCase().includes(query)) || undefined}>{post.text ? <Marked text={post.text} query={query} /> : detail}</small>}
          <span className="hint">{date.format(post.saved_at * 1000)}</span>
        </span>
        {post.thumb && <img src={thumbUrl(post.thumb)} alt="" loading="lazy" />}
      </button>
      <button type="button" className="icon-button later-remove" onClick={onRemove} aria-label={tr(`${title} を一覧から削除`, `Remove ${title} from the list`)} title={tr("一覧から削除", "Remove from list")}><IconClose /></button>
      <div className="later-tags">
        {tags.filter((t) => post.tags.includes(t.id)).map((t) => (
          <span key={t.id} className="later-chip" style={tagStyle(t)}><Marked text={t.name} query={query} /></span>
        ))}
        <button ref={toggle} type="button" className="later-add" aria-expanded={picking} onClick={() => onPick(!picking)}>{tr("＋ タグ", "+ Tag")}</button>
      </div>
      {picking && (
        <div ref={picker} className="later-picker" role="group" aria-label={tr("タグ", "Tags")} onKeyDown={(e) => e.key === "Escape" && !e.nativeEvent.isComposing && close()}>
          {tags.length > 0 && (
            <div className="later-picker-tags">
              {tags.map((t) => {
                const on = post.tags.includes(t.id);
                return <button key={t.id} type="button" className="later-tab" style={tagStyle(t)} aria-pressed={on} onClick={() => onEdit({ type: on ? "detach" : "attach", url: post.url, id: t.id })}>{t.name}</button>;
              })}
            </div>
          )}
          <TagForm onAdd={(name) => { onEdit({ type: "create", name, post: post.url }); return true; }} />
          <button type="button" className="secondary later-picker-close" onClick={close}>{tr("閉じる", "Close")}</button>
        </div>
      )}
    </li>
  );
}
