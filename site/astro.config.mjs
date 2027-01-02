import starlight from "@astrojs/starlight";
import { defineConfig } from "astro/config";

const page = (slug, ja, en) => ({ slug, label: ja, translations: { en } });

export default defineConfig({
  site: "https://mui-muimui.github.io",
  base: "/snacchi",
  trailingSlash: "always",
  // アプリのアイコンと図は、サイトの外（design/、docs/）にあるものをそのまま使う
  vite: { server: { fs: { allow: [".."] } } },
  integrations: [
    starlight({
      title: "snacchi",
      logo: { src: "../design/icon/app-icon.svg", alt: "" },
      favicon: "/favicon.svg",
      social: [{ icon: "github", label: "GitHub", href: "https://github.com/Mui-MuiMui/snacchi" }],
      customCss: ["./src/styles/site.css"],
      locales: { root: { label: "日本語", lang: "ja" }, en: { label: "English", lang: "en" } },
      sidebar: [
        page("features", "機能紹介", "Features"),
        {
          label: "マニュアル",
          translations: { en: "Manual" },
          items: [
            page("manual/install-windows", "Windows 版のインストール", "Install on Windows"),
            page("manual/install-android", "Android 版のインストール", "Install on Android"),
            page("manual/update", "アプリの更新", "Update the app"),
            page("manual/basics", "基本の使い方", "Basics"),
            page("manual/refresh-and-notifications", "自動更新と通知", "Auto-refresh and notifications"),
            page("manual/search", "まとめて検索", "Search sites"),
            page("manual/start-page", "最初に開くページ", "Start page"),
            page("manual/save-liked", "いいねした投稿の保存", "Save posts you like"),
            page("manual/read-later", "あとで見る", "Save for later"),
            page("manual/profile-sync", "プロファイルの同期", "Sync profiles"),
            page("manual/column-sets", "カラムのセット", "Column sets"),
            page("manual/android-links", "リンクを snacchi で開く（Android）", "Open links in snacchi (Android)"),
            page("manual/open-url", "URL を指定して開く（Windows）", "Open a URL from outside (Windows)"),
            page("manual/settings", "そのほかの設定", "Other settings"),
          ],
        },
        page("faq", "よくある質問", "FAQ"),
        page("release-notes", "リリースノート", "Release notes"),
      ],
    }),
  ],
});
