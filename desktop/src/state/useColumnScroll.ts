import { useCallback, useEffect, useRef, type RefObject } from "react";
import { getBackend } from "../ipc";

/** 1 フレームで、残りのこの割合だけ進む */
const EASE = 0.35;

/** カラムの列を横に滑らかに動かす。サイトの上の横スクロール（`scroll_columns`）も受ける */
export function useColumnScroll(scroller: RefObject<HTMLElement | null>): (dx: number) => void {
  const anim = useRef<{ frame: number; target: number } | null>(null);

  const scrollColumns = useCallback(
    (dx: number) => {
      const el = scroller.current;
      if (!el) return;
      const from = anim.current?.target ?? el.scrollLeft;
      const target = Math.max(0, Math.min(el.scrollWidth - el.clientWidth, from + dx));
      if (anim.current) {
        anim.current.target = target;
        return;
      }
      const step = () => {
        const a = anim.current;
        if (!a) return;
        const rest = a.target - el.scrollLeft;
        if (Math.abs(rest) < 2) {
          el.scrollLeft = a.target;
          anim.current = null;
          return;
        }
        el.scrollLeft += Math.abs(rest * EASE) < 1 ? Math.sign(rest) : rest * EASE;
        a.frame = requestAnimationFrame(step);
      };
      anim.current = { frame: requestAnimationFrame(step), target };
    },
    [scroller],
  );

  useEffect(() => {
    let disposed = false;
    let unlisten = () => {};
    void getBackend()
      .then((b) => b.listen("scroll_columns", scrollColumns))
      .then((u) => (disposed ? u() : (unlisten = u)));
    return () => {
      disposed = true;
      unlisten();
      if (anim.current) cancelAnimationFrame(anim.current.frame);
      anim.current = null;
    };
  }, [scrollColumns]);

  return scrollColumns;
}
