import { useCallback } from "react";
import type { ColumnId } from "../bindings/ColumnId";
import { iconFrom, pickImage } from "../iconImage";
import { getBackend } from "../ipc";
import { tr } from "../lang";
import type { Shell } from "./useShell";

export type IconSource = "file" | "favicon";

/** 選んだ画像かファビコンを小さくして、カラムのアイコンにする */
export function useColumnIcon(apply: Shell["apply"], showNotice: Shell["showNotice"]): (id: ColumnId, from: IconSource) => void {
  return useCallback((id, from) => void (async () => {
    const image = from === "file" ? await pickImage() : await (await getBackend()).fetchFavicon(id);
    if (image === null) return;
    const icon = await iconFrom(image, from === "file" ? "cover" : "contain").catch(() => null);
    if (icon) await apply({ type: "set_column_icon", id, icon }).catch(() => {}); // 断られた理由は、Rust が知らせる
    else showNotice({ column: id, message: tr("この画像は、アイコンにできません", "This image can’t be used as an icon"), failed: true });
  })(), [apply, showNotice]);
}
