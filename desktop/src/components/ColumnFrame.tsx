import { useEffect, useRef, useState } from "react";
import type { Column } from "../bindings/Column";
import type { ColumnStatus } from "../bindings/ColumnStatus";
import type { ColumnWidth } from "../bindings/ColumnWidth";
import type { DownloadProgress } from "../bindings/DownloadProgress";
import type { NavigateAction } from "../bindings/NavigateAction";
import type { WorkspaceCommand } from "../bindings/WorkspaceCommand";
import { columnKind, displayUrl, refreshLabel, type ColumnKind } from "../columnView";
import { useOverlay } from "../state/useOverlay";
import { IconBack, IconBox, IconCheck, IconClock, IconForward, IconMore, IconReload, IconWarn } from "./Icons";
import { SiteMark } from "./SiteMark";

type Props = {
  column: Column;
  profileName: string;
  status: ColumnStatus | undefined;
  notice?: string;
  progress?: DownloadProgress;
  /** 失敗の表示を見せるとき（開発用のギャラリー）だけ使う */
  failed?: boolean;
  onApply: (cmd: WorkspaceCommand) => void;
  onNavigate: (action: NavigateAction) => void;
  /** ヘッダーを別のカラムの上に落としたとき、落とされたカラムの位置へ動かす */
  onReorder?: (draggedId: string) => void;
};

const WIDTHS: Array<[ColumnWidth, string]> = [["narrow", "狭い"], ["normal", "標準"], ["wide", "広い"]];
const REFRESH: Array<[number | null, string]> = [[null, "しない"], [60, "1 分ごと"], [300, "5 分ごと"], [900, "15 分ごと"]];

const CHIP: Partial<Record<ColumnKind, string>> = { suspended: "休止中", discarded: "閉じています", failed: "オフライン", login: "ログイン前" };

export function ColumnFrame({ column, profileName, status, notice, progress, failed, onApply, onNavigate, onReorder }: Props) {
  const kind = columnKind(status, failed);
  const [menuOpen, setMenuOpen] = useState(false);
  useOverlay(menuOpen);
  const url = status?.url || column.url;
  const auto = refreshLabel(column.auto_refresh_secs);
  const chip = CHIP[kind];
  const newItems = status?.new_items ?? 0;

  return (
    <section
      className="column" data-kind={kind} data-width={column.width} aria-label={profileName}
      onDragOver={onReorder ? (e) => e.preventDefault() : undefined}
      onDrop={onReorder ? (e) => onReorder(e.dataTransfer.getData("text/plain")) : undefined}
    >
      <header className="column-header">
        <div className="column-title" draggable={onReorder !== undefined} onDragStart={(e) => e.dataTransfer.setData("text/plain", column.id)}>
          <SiteMark site={column.site} size={22} />
          <span className="column-name">{profileName}</span>
          {status?.account && <span className="column-account" title="ページにログインしているアカウント">@{status.account}</span>}
          <span className="spacer" />
          {chip && <span className="chip" data-tone={kind === "failed" ? "danger" : undefined}>{chip}</span>}
          {auto && <span className="chip chip-plain"><IconClock />{auto}</span>}
          {newItems > 0 && <span className="chip chip-accent">新着 {newItems}</span>}
          <button className="icon-button" type="button" aria-label="カラムのメニュー" aria-expanded={menuOpen} onClick={() => setMenuOpen((o) => !o)}><IconMore /></button>
        </div>
        <div className="column-url" role={notice ? "status" : undefined} data-mode={progress ? "progress" : notice ? "notice" : "url"}>
          {progress ? (
            <ProgressRow progress={progress} />
          ) : notice ? (
            <><span className="notice-icon"><IconCheck /></span><span className="url-text">{notice}</span></>
          ) : (
            <>
              <button className="icon-button small" type="button" aria-label="戻る" disabled={!status?.can_go_back} onClick={() => onNavigate({ type: "back" })}><IconBack /></button>
              <button className="icon-button small" type="button" aria-label="進む" disabled={!status?.can_go_forward} onClick={() => onNavigate({ type: "forward" })}><IconForward /></button>
              <button className="icon-button small" type="button" aria-label="再読み込み" onClick={() => onNavigate({ type: "reload" })}><IconReload /></button>
              <span className="url-text" title={url}>{displayUrl(url)}</span>
            </>
          )}
          {kind === "loading" && !progress && <span className="load-bar" role="progressbar" aria-label="読み込み中" />}
        </div>
        {menuOpen && (
          <ColumnMenu column={column} onApply={onApply} onClose={() => setMenuOpen(false)} />
        )}
      </header>
      <div className="column-body" data-column-body={column.id}>
        <Placeholder kind={kind} onOpen={() => onNavigate({ type: "open", url })} onReload={() => onNavigate({ type: "reload" })} />
      </div>
    </section>
  );
}

function ProgressRow({ progress }: { progress: DownloadProgress }) {
  const { received_bytes: got, total_bytes: total } = progress;
  const ratio = total ? Math.min(1, got / total) : null;
  const mb = (n: number) => `${(n / 1_000_000).toFixed(1)} MB`;
  return (
    <>
      <span className="url-text">{progress.file_name}</span>
      <span className="progress-track" role="progressbar" aria-valuenow={ratio === null ? undefined : Math.round(ratio * 100)} aria-label="保存の進み具合">
        <span className="progress-fill" data-indeterminate={ratio === null} style={ratio === null ? undefined : { width: `${ratio * 100}%` }} />
      </span>
      <span className="progress-text">{total ? `${mb(got)} / ${mb(total)}` : mb(got)}</span>
    </>
  );
}

function Placeholder({ kind, onOpen, onReload }: { kind: ColumnKind; onOpen: () => void; onReload: () => void }) {
  if (kind === "discarded")
    return <Message icon={<IconBox />} title="しばらく使っていないので閉じました" text="URL は覚えているので、続きから開けます" button="開き直す" onClick={onOpen} />;
  if (kind === "failed")
    return <Message icon={<IconWarn />} title="ページを読み込めませんでした" text="ネットワークを確認してから、もう一度試してください" button="再試行" onClick={onReload} />;
  if (kind === "suspended")
    return <Message title="休止中" text="見える位置に戻すと、自動で再開します" />;
  return null;
}

function Message({ icon, title, text, button, onClick }: { icon?: React.ReactNode; title: string; text: string; button?: string; onClick?: () => void }) {
  return (
    <div className="placeholder">
      {icon}
      <div className="placeholder-title">{title}</div>
      <div className="placeholder-text">{text}</div>
      {button && <button className="secondary" type="button" onClick={onClick}>{button}</button>}
    </div>
  );
}

function ColumnMenu({ column, onApply, onClose }: { column: Column; onApply: (c: WorkspaceCommand) => void; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const away = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node) && !(e.target as Element).closest("[aria-label='カラムのメニュー']")) onClose();
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", key);
    };
  }, [onClose]);

  return (
    <div className="menu" role="menu" ref={ref}>
      <div className="menu-label">幅</div>
      <div className="menu-row" role="group" aria-label="幅">
        {WIDTHS.map(([w, label]) => (
          <button key={w} type="button" role="menuitemradio" aria-checked={column.width === w} onClick={() => onApply({ type: "set_column_width", id: column.id, width: w })}>{label}</button>
        ))}
      </div>
      <div className="menu-label">自動更新</div>
      <div className="menu-row wrap" role="group" aria-label="自動更新">
        {REFRESH.map(([secs, label]) => (
          <button key={label} type="button" role="menuitemradio" aria-checked={column.auto_refresh_secs === secs} onClick={() => onApply({ type: "set_auto_refresh", id: column.id, every_secs: secs })}>{label}</button>
        ))}
      </div>
      <label className="menu-check">
        <input type="checkbox" checked={column.notify} onChange={(e) => onApply({ type: "set_notify", id: column.id, on: e.target.checked })} />通知する
      </label>
      <hr />
      <button className="menu-danger" type="button" role="menuitem" onClick={() => { onClose(); onApply({ type: "remove_column", id: column.id }); }}>このカラムを閉じる</button>
    </div>
  );
}
