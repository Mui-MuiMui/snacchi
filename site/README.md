# 使い方のサイト

snacchi の機能紹介、マニュアル、FAQ、リリースノート。[Astro](https://astro.build/) の [Starlight](https://starlight.astro.build/) で作り、GitHub Pages（`https://mui-muimui.github.io/snacchi/`）で公開する。

アプリのワークスペース（ルートの `pnpm-workspace.yaml`）には入れていない。アプリの CI とリリースで、サイトの部品をインストールさせないため。

## 手元で見る

```powershell
cd site
pnpm install
pnpm dev        # http://localhost:4321/snacchi/ 。書き換えるとすぐに反映される。検索は使えない
pnpm build      # dist/ に作り、リンク切れも調べる
pnpm preview    # 作ったものを見る。検索も使える
```

## 文を書く

- 日本語は `src/content/docs/`、英語は `src/content/docs/en/`。同じ名前のファイルを必ず両方直す
- 利用者がする操作は「〜します」、アプリが自動でする動作は「〜されます」と書く
- 具体的に短く書く。「適切に」「柔軟に」のような曖昧な言葉、比喩、同じ説明の繰り返しを避ける。体言止めは箇条書きと表の中だけにする
- 見出しに「です・ます」を付けない。言葉の決まりはリポジトリの `CLAUDE.md` と同じで、`node scripts/wording/check.mjs`（`pnpm check` に入っている）が調べる
- 書く内容は、実際の画面とコードで確かめる。画面の文字は、アプリの `tr("日本語", "English")` のとおりに書く
- リンクは `../basics/` のような相対パスで書く

## リリースノートに新しいバージョンを足す

`src/content/docs/release-notes.mdx` と `en/release-notes.mdx` の、いちばん上のバージョンの前に、次の形で足す。GitHub のリリースの説明文を短くしたものにする。

```mdx
## x.y.z

2026 年 1 月 1 日公開（[GitHub のリリース](https://github.com/Mui-MuiMui/snacchi/releases/tag/vx.y.z)）

### 新機能

- **[機能の名前](../manual/<ページ>/#<見出し>)**：できるようになったことを 1〜2 文で書く。

### 変更

### 不具合の修正

- 直した不具合（Windows・Android）。
```

- 見出しは「新機能」「変更」「不具合の修正」の順にし、中身がないものは省く。英語は「New features」「Changes」「Fixes」
- 新機能は、説明のページを先に作ってリンクする。使い方はそのページに書き、ここでは繰り返さない。つながらないリンクは `pnpm build` が見つける
- 「Windows」「Android」の片方だけの項目には、それを書く。日付は日本時間
- まだリリースしていない機能を載せたまま、サイトを公開しない
- セキュリティに関わる修正は、GitHub のリリースに書いた以上のことを書かない

## 画面を載せる

`<Shot name="windows-main" alt="…" />` と書く。画像と、囲む場所は別に持つ。

| ファイル | 中身 |
|---|---|
| `src/shots/<ja か en>/<名前>.webp` | 画面だけの画像。枠線は焼き込まない |
| `src/shots/<ja か en>/<名前>.json` | 囲む場所。画像に対する %（`x`・`y`・`w`・`h`）。2 つ以上あると、並び順に番号が付く |

`android-` で始まるものは、スマホの絵の枠に入る（`src/components/Shot.astro`）。画像を差し替えるときは、同じ名前で置き換え、位置が変わっていれば `.json` も直す。

**タイムライン、アカウント名、個人の情報を写さない。** 実機の画面を使うときは、通知のアイコンなども確かめる。

### Windows の画面を撮る

アプリの画面のコードを、開発用の見本データ（`desktop/src/dev/mockBackend.ts` の `scenario=guide`）で開いて撮る。先にルートで `pnpm install` をしておく。Edge を使う。

```powershell
node scripts/shots-windows.mjs            # すべて（日本語と英語）
node scripts/shots-windows.mjs sets       # 名前に sets が付くもの
```

### Android の画面を撮る

Play ストア入りの Android 17 のエミュレーターを、ログインせずに使う。**中の snacchi を何度もアンインストールするので、撮影用の仮想スマホを別に作る。** この PC には `snacchi-guide`（Chrome の初回画面は済み）がある。

```powershell
$env:ADB = "<Android SDK>\platform-tools\adb.exe"; $env:SERIAL = "emulator-5554"
$env:RELEASE_APK = "<最新のリリースの snacchi.apk>"; $env:OLD_APK = "<ひとつ前のリリースの snacchi.apk>"
$env:DEBUG_APK = "<手元のサーバーを見に行くデバッグ用の APK。docs/release.md>"; $env:NEXT_VERSION = "1.0.0"
node scripts/shots-android.mjs ja download install update dialog add app
```

| 名前 | 撮るもの |
|---|---|
| `download` | Chrome でのダウンロードの警告と、Chrome からのインストールの許可。Chrome の初回画面は、先に手で済ませておく |
| `install` | 初めてのインストール |
| `scan` | Play プロテクトの「アプリをスキャン」。`$env:SCAN_APK` に、まだスキャンしていない古いリリースの APK を指定する（一度スキャンされた APK では警告が出ないことがある） |
| `update` | `OLD_APK` から最新のリリースへの更新 |
| `dialog` | 更新のダイアログ |
| `add`、`app` | カラムの追加、メニュー、リンクの設定 |
| `icon` | カラムのアイコンの変更 |
| `search` | まとめて検索 |
| `later` | 「あとで見る」の一覧 |
| `sync` | PC との同期の設定 |
| `profiles` | PC にあるプロファイルから選ぶ画面 |

## 公開する

**公開の前に、毎回ユーザーの許可をもらう。**

変更を dev にマージしてから、Actions の「Site」を手で開始する（`gh workflow run Site --ref dev`）。公開できるのは dev からだけ。
