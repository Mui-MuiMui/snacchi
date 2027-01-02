import { useEffect, useId } from "react";
import { tr } from "../lang";
import { useOverlay } from "../state/useOverlay";

/** `danger` は、削除など取り消せない操作 */
type Props = { title: string; text?: string; action: string; danger?: boolean; later?: { label: string; onClick: () => void }; onConfirm: () => void; onClose: () => void };

const focus = (el: HTMLElement | null) => el?.focus();

/**
 * 取り返しのつかないことの前に確かめる。最初は「キャンセル」を選んでおく。
 * `later` があれば「キャンセル」の代わりに出す。急に出るダイアログなので、入力中の Enter で押されないように、どのボタンも選ばない
 */
export function ConfirmDialog({ title, text, action, danger, later, onConfirm, onClose }: Props) {
  useOverlay(true);
  const titleId = useId();
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onClose]);

  return (
    <div className="backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="dialog" ref={later && focus} tabIndex={-1} role="alertdialog" aria-modal="true" aria-labelledby={titleId}>
        <h2 id={titleId}>{title}</h2>
        {text && <p>{text}</p>}
        <div className="dialog-actions">
          <button type="button" className="secondary plain" onClick={later?.onClick ?? onClose} autoFocus={!later}>{later?.label ?? tr("キャンセル", "Cancel")}</button>
          <button type="button" className="primary" data-danger={danger || undefined} onClick={onConfirm}>{action}</button>
        </div>
      </div>
    </div>
  );
}
