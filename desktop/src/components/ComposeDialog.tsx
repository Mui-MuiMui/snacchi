import { useEffect, useId, useState } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { Profile } from "../bindings/Profile";
import { tr } from "../lang";
import { postLength } from "../postLength";
import { useOverlay } from "../state/useOverlay";
import { SitePicker, useSiteChoice, type SiteChoice } from "./SitePicker";

/** 書いた文も覚えておく。入れられなかったときや、間違えて閉じたときに、書き直さなくてよいように */
export type ComposeState = { text: string; choice: SiteChoice };

type Props = {
  /** 投稿できるカラム */
  columns: Column[];
  profiles: Profile[];
  statuses: Record<string, ColumnStatus>;
  initial: ComposeState;
  onSubmit: (state: ComposeState, columns: string[]) => void;
  onClose: (state: ComposeState) => void;
};

/** 文を 1 回書いて、選んだサイトの投稿欄に入れる。投稿のボタンは、サイトで利用者が押す */
export function ComposeDialog({ columns, profiles, statuses, initial, onSubmit, onClose }: Props) {
  useOverlay(true);
  const titleId = useId();
  const [text, setText] = useState(initial.text);
  const sites = useSiteChoice(columns, statuses, initial.choice);
  const state = { text, choice: sites.choice };
  const canSubmit = text.trim() !== "" && sites.targets.length > 0;

  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && !e.isComposing && onClose(state);
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  });

  return (
    <div className="backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose(state)}>
      <form className="dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} onSubmit={(e) => { e.preventDefault(); if (canSubmit) onSubmit(state, sites.targets); }}>
        <h2 id={titleId}>{tr("まとめて入力", "Write a post")}</h2>
        <textarea className="text-input compose-text" rows={6} aria-label={tr("投稿する文", "Post text")} value={text} autoFocus onFocus={(e) => e.target.select()} onChange={(e) => setText(e.target.value)} />
        <SitePicker
          choice={sites} profiles={profiles} statuses={statuses}
          detail={(site, picked) => {
            const length = postLength(site, text.trim());
            return (
              <>
                <small className="site-account">{profiles.find((p) => p.id === picked.profile)?.name}</small>
                {length ? <small className="site-detail" data-over={length.used > length.max || undefined}>{length.used} / {length.max}</small> : <small className="site-detail">{tr("コピーのみ", "Copy only")}</small>}
              </>
            );
          }}
        />
        <div className="dialog-actions">
          <button type="button" className="secondary" onClick={() => onClose(state)}>{tr("キャンセル", "Cancel")}</button>
          <button type="submit" className="primary" disabled={!canSubmit}>{tr("投稿欄に入力", "Fill in")}</button>
        </div>
      </form>
    </div>
  );
}
