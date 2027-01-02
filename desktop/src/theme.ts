import tokens from "../../design/tokens.json";
import type { SiteId } from "./bindings/SiteId";
import type { TagColor } from "./bindings/TagColor";
import { tr } from "./lang";

type Themed = { light: string; dark: string };

function themeBlock(selector: string, mode: "light" | "dark"): string {
  const lines: string[] = [];
  for (const [name, v] of Object.entries(tokens.color as Record<string, Themed>)) {
    lines.push(`--color-${name}: ${v[mode]};`);
  }
  for (const [name, v] of Object.entries(tokens.site as Record<string, { mono: string } & Themed>)) {
    lines.push(`--site-${name}: ${v[mode]};`);
  }
  for (const [name, v] of Object.entries(tokens.tag as Record<string, Themed>)) {
    lines.push(`--tag-${name}: ${v[mode]};`);
  }
  // 淡い背景に混ぜる色の濃さ
  lines.push(`--tint: ${mode === "light" ? 13 : 20}%;`);
  return `${selector} { ${lines.join(" ")} }`;
}

function fixedVars(): string {
  const lines: string[] = [];
  tokens.space.forEach((v) => lines.push(`--space-${v}: ${v}px;`));
  for (const [name, v] of Object.entries(tokens.radius)) lines.push(`--radius-${name}: ${v}px;`);
  for (const [name, v] of Object.entries(tokens.size)) {
    if (typeof v === "number") lines.push(`--size-${name}: ${v}px;`);
    else for (const [k, n] of Object.entries(v)) lines.push(`--size-${name}-${k}: ${n}px;`);
  }
  for (const [name, v] of Object.entries(tokens.font.size)) {
    lines.push(`--font-${name}: ${v.weight} ${v.size}px/1.5 var(--font-family);`);
  }
  lines.push(`--font-family: ${tokens.font.family.windows};`);
  lines.push(`--font-mono: ${tokens.font.mono};`);
  return `:root { ${lines.join(" ")} }`;
}

/** design/tokens.json を CSS 変数にして読み込む。`--color-*` はライト・ダークで切り替わる */
export function installTokens(): void {
  const css = [
    fixedVars(),
    themeBlock(":root", "light"),
    themeBlock(":root[data-theme='dark']", "dark"),
    `@media (prefers-color-scheme: dark) { ${themeBlock(":root:not([data-theme='light'])", "dark")} }`,
  ].join("\n");
  const el = document.createElement("style");
  el.dataset.source = "design/tokens.json";
  el.textContent = css;
  document.head.append(el);
}

export const SITE_MONO = Object.fromEntries(
  Object.entries(tokens.site).map(([id, s]) => [id, s.mono]),
) as Record<string, string>;

/** 設定の外観を反映する。`system` は属性を外して OS の設定（prefers-color-scheme）に任せる */
export function applyTheme(theme: "light" | "dark" | "system"): void {
  const root = document.documentElement;
  if (theme === "system") root.removeAttribute("data-theme");
  else root.dataset.theme = theme;
}

/** タグに選べる色 */
export const TAG_COLORS = Object.keys(tokens.tag) as TagColor[];

/** 画面に並べる順 */
export const SITES = Object.keys(tokens.site) as SiteId[];

export const siteName = (site: SiteId): string => tr(tokens.site[site].name, tokens.site[site].name_en);
