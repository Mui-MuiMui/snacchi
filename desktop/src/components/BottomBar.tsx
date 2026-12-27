import { useEffect, useRef, useState, type RefObject } from "react";
import { columnCount as columns } from "../columnView";
import { tr } from "../lang";

type Props = { scroller: RefObject<HTMLElement | null>; columnCount: number; suspendedCount: number; notice: string | null };

/** 下のバー。横スクロールの操作（サイトの上のホイールは使えない）と、カラム数・休止中の数、カラムに結び付かない知らせ */
export function BottomBar({ scroller, columnCount, suspendedCount, notice }: Props) {
  return (
    <footer className="bottom-bar">
      <ScrollTrack scroller={scroller} />
      <span className="bottom-text" role={notice ? "status" : undefined}>
        {notice ?? `${columns(columnCount)} · ${tr(`休止中 ${suspendedCount}`, `${suspendedCount} paused`)}`}
      </span>
    </footer>
  );
}

function ScrollTrack({ scroller }: { scroller: RefObject<HTMLElement | null> }) {
  const [m, setM] = useState({ left: 0, width: 1 });
  const track = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const update = () => setM({ left: el.scrollLeft / el.scrollWidth, width: el.clientWidth / el.scrollWidth });
    update();
    el.addEventListener("scroll", update, { passive: true });
    const ro = new ResizeObserver(update);
    ro.observe(el);
    [...el.children].forEach((c) => ro.observe(c));
    const mo = new MutationObserver(() => { update(); [...el.children].forEach((c) => ro.observe(c)); });
    mo.observe(el, { childList: true });
    return () => { el.removeEventListener("scroll", update); ro.disconnect(); mo.disconnect(); };
  }, [scroller]);

  const seek = (clientX: number, grab: number) => {
    const el = scroller.current, t = track.current;
    if (!el || !t) return;
    const r = t.getBoundingClientRect();
    el.scrollLeft = ((clientX - r.left) / r.width - grab) * el.scrollWidth;
  };
  const onDown = (e: React.PointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    const onThumb = (e.target as HTMLElement).dataset.thumb !== undefined;
    const grab = onThumb ? (e.clientX - r.left) / r.width - m.left : m.width / 2;
    e.currentTarget.setPointerCapture(e.pointerId);
    seek(e.clientX, grab);
    const move = (ev: PointerEvent) => seek(ev.clientX, grab);
    const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const overflow = m.width < 0.999;
  return (
    <div className="scroll-track" ref={track} onPointerDown={overflow ? onDown : undefined} role="scrollbar" aria-orientation="horizontal" aria-label={tr("カラムの横スクロール", "Scroll columns")} aria-controls="columns" aria-valuenow={Math.round(m.left * 100)} data-overflow={overflow}>
      {overflow && <div className="scroll-thumb" data-thumb style={{ left: `${m.left * 100}%`, width: `${m.width * 100}%` }} />}
    </div>
  );
}
