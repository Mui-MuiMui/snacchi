/** アイコンの 1 辺（px）。いちばん大きく出す Android の 40 dp が、画素の細かい画面でもぼやけないように */
const SIDE = 128;

/** 画像のファイルを選んでもらう。選ばなければ null */
export function pickImage(): Promise<string | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = "image/*";
    input.addEventListener("cancel", () => resolve(null));
    input.addEventListener("change", () => {
      const file = input.files?.[0];
      if (!file) return resolve(null);
      const reader = new FileReader();
      reader.onloadend = () => resolve(typeof reader.result === "string" ? reader.result : "");
      reader.readAsDataURL(file);
    });
    input.click();
  });
}

/** `Column.icon` の形（小さな正方形の WebP）にする。`cover` は余りを切り、`contain` は全体を入れる。画像として読めなければ失敗する */
export async function iconFrom(src: string, fit: "cover" | "contain"): Promise<string> {
  const image = new Image();
  image.src = src;
  await image.decode();
  // 大きさの書かれていない SVG は 0 になる
  const [w, h] = [image.naturalWidth || SIDE, image.naturalHeight || SIDE];
  const scale = (fit === "cover" ? Math.max : Math.min)(SIDE / w, SIDE / h);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIDE;
  const ctx = canvas.getContext("2d")!;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(image, (SIDE - w * scale) / 2, (SIDE - h * scale) / 2, w * scale, h * scale);
  return canvas.toDataURL("image/webp", 0.9);
}
