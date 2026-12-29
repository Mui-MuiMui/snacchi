import { useCallback, useRef } from "react";
import type { ColumnId } from "../bindings/ColumnId";
import { iconFrom, pickImage } from "../iconImage";
import { getBackend } from "../ipc";
import { tr } from "../lang";
import type { Shell } from "./useShell";

/** `none` は、サイトのマークに戻す */
export type IconSource = "file" | "favicon" | "none";

/** 候補を順に試し、最初に開けた画像から作る。なければ null */
async function fromFavicon(id: ColumnId): Promise<string | null> {
  const backend = await getBackend();
  for (let skip = 0; ; skip++) {
    const found = await backend.fetchFavicon(id, skip);
    if (!found) return null;
    const icon = await iconFrom(found.image, "contain").catch(() => null);
    if (icon) return icon;
    skip = found.index;
  }
}

/** 選んだ画像かファビコンを小さくして、カラムのアイコンにする。時間のかかった前の操作は、あとの操作を上書きしない */
export function useColumnIcon(apply: Shell["apply"], showNotice: Shell["showNotice"]): (id: ColumnId, from: IconSource) => void {
  const latest = useRef<Record<ColumnId, symbol>>({});
  return useCallback((id, from) => void (async () => {
    const image = from === "file" ? await pickImage() : null;
    if (from === "file" && image === null) return;
    const mine = (latest.current[id] = Symbol());
    if (from === "none") return apply({ type: "set_column_icon", id, icon: null });
    const icon = image === null ? await fromFavicon(id) : await iconFrom(image, "cover").catch(() => null);
    if (latest.current[id] !== mine) return;
    if (icon) return apply({ type: "set_column_icon", id, icon }).catch(() => {}); // 断られた理由は、Rust が知らせる
    const message = image === null ? tr("ファビコンを取得できませんでした", "Couldn’t get the site’s favicon") : tr("この画像は、アイコンにできません", "This image can’t be used as an icon");
    showNotice({ column: id, message, failed: true });
  })(), [apply, showNotice]);
}
