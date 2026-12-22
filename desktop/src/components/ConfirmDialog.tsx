import { useEffect, useId } from "react";
import { useOverlay } from "../state/useOverlay";

type Props = { title: string; text: string; action: string; onConfirm: () => void; onClose: () => void };

/** 取り返しのつかないことの前に確かめる。最初は「キャンセル」を選んでおく */
export function ConfirmDialog({ title, text, action, onConfirm, onClose }: Props) {
  useOverlay(true);
  const titleId = useId();
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onClose]);

  return (
    <div className="backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="dialog" role="alertdialog" aria-modal="true" aria-labelledby={titleId}>
        <h2 id={titleId}>{title}</h2>
        <p>{text}</p>
        <div className="dialog-actions">
          <button type="button" className="secondary" onClick={onClose} autoFocus>キャンセル</button>
          <button type="button" className="primary" onClick={onConfirm}>{action}</button>
        </div>
      </div>
    </div>
  );
}
