import { useCallback, useRef } from "react";
import type { ColumnId } from "../bindings/ColumnId";
import { iconFrom, pickImage } from "../iconImage";
import { getBackend } from "../ipc";
import { tr } from "../lang";
import type { Shell } from "./useShell";

/** `none` は、サイトのマークに戻す */
export type IconSource = "file" | "favicon" | "none";

/** 選んだ画像かファビコンを小さくして、カラムのアイコンにする。時間のかかった前の操作は、あとの操作を上書きしない */
export function useColumnIcon(apply: Shell["apply"], showNotice: Shell["showNotice"]): (id: ColumnId, from: IconSource) => void {
  const latest = useRef<Record<ColumnId, symbol>>({});
  return useCallback((id, from) => void (async () => {
    const mine = (latest.current[id] = Symbol());
    if (from === "none") return apply({ type: "set_column_icon", id, icon: null });
    const image = from === "file" ? await pickImage() : await (await getBackend()).fetchFavicon(id);
    if (image === null) return;
    const icon = await iconFrom(image, from === "file" ? "cover" : "contain").catch(() => null);
    if (latest.current[id] !== mine) return;
    if (icon) await apply({ type: "set_column_icon", id, icon }).catch(() => {}); // 断られた理由は、Rust が知らせる
    else showNotice({ column: id, message: tr("この画像は、アイコンにできません", "This image can’t be used as an icon"), failed: true });
  })(), [apply, showNotice]);
}
