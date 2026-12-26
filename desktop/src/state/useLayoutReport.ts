import { useEffect, type RefObject } from "react";
import type { LayoutReport } from "../bindings/LayoutReport";
import { getBackend } from "../ipc";

const toRect = (r: DOMRect) => ({ x: r.x, y: r.y, width: r.width, height: r.height });

/**
 * カラム本体の空き枠（`[data-column-body]`）の位置を測って Rust に知らせる。
 * サイトの上に描くもの（`[data-over-sites]`）があれば、その場所も知らせ、サイトの WebView を切り抜いてもらう。
 * 大きさが変わったとき、横スクロールしたとき、カラムやメニューが増減したときに送る。
 */
export function useLayoutReport(container: RefObject<HTMLElement | null>, columnKey: string, enabled: boolean): void {
  useEffect(() => {
    const root = container.current;
    if (!root || !enabled) return;
    let frame = 0;
    let last = "";
    const send = () => {
      frame = 0;
      const rects = [...root.querySelectorAll<HTMLElement>("[data-column-body]")].map((el) => ({
        column: el.dataset.columnBody!,
        rect: toRect(el.getBoundingClientRect()),
      }));
      const cutouts = [...root.querySelectorAll<HTMLElement>("[data-over-sites]")].map((el) => ({
        rect: toRect(el.getBoundingClientRect()),
        radius: parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0,
      }));
      const report: LayoutReport = { rects, viewport: toRect(root.getBoundingClientRect()), cutouts };
      const json = JSON.stringify(report);
      if (json === last) return;
      last = json;
      void getBackend().then((b) => b.reportLayout(report));
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(send);
    };
    const ro = new ResizeObserver(schedule);
    ro.observe(root);
    root.querySelectorAll("[data-column-body]").forEach((el) => ro.observe(el));
    const mo = new MutationObserver(schedule);
    mo.observe(root, { childList: true, subtree: true });
    root.addEventListener("scroll", schedule, { passive: true });
    window.addEventListener("resize", schedule);
    schedule();
    return () => {
      ro.disconnect();
      mo.disconnect();
      root.removeEventListener("scroll", schedule);
      window.removeEventListener("resize", schedule);
      cancelAnimationFrame(frame);
    };
  }, [container, columnKey, enabled]);
}
