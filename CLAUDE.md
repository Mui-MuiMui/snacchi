# snacchi

X・Bluesky・Pommu・Chiact・mixi2・くるっぷ・Misskey.io・Threads をカラムで並べて見るブラウザアプリ。Windows 版は Tauri v2（Rust）＋ React、Android 版は Kotlin。サイトアダプタは TypeScript で両方に共通。

## 進め方

- **dev が本線（既定ブランチ）**。PR は dev 向け。main はリリース用で、**main へのマージは毎回、先にユーザーの許可をもらう**
- マージの前に、手元の `pnpm check` と GitHub の CI の両方を通す
- Issue は `Refs #n` で参照する。`Closes` は使わない。Issue は、マージ後に確かめ方をコメントして指示役が閉じる（人の確認が要るものは Project の Status を「人間確認待ち」にする）
- 文書は `docs/` に置く。設計は `docs/architecture.md`、リリースの手順とバージョンの決まりは `docs/release.md`、要件は `docs/requirements.md`、画面案の依頼書は `docs/design-brief.md`
- PR の本文は `.github/pull_request_template.md` の見出し（対応する Issue / 変更点 / 確認したこと / 人間が確認すること）に沿って書く

## 利用者向けの日本語

- 画面の文字、通知、README、リリースノート、Issue、PR の文は、アプリの説明でふつうに使う言葉（カタカナ語を含む）で書く。無理に和語にしない（× 新しい版 → ○ 新しいバージョン）
- 使わない言葉の一覧は `scripts/wording/rules.mjs`。画面の文字、README、使い方のサイト、Issue と PR のテンプレートに残っていると `pnpm check` と CI が失敗する。docs/ とコードのコメントは対象外
- これらの文を変えたら、PR を出す前に、書いた本人とは別のサブエージェントに `.claude/skills/review-japanese` のスキルで見直させる。見つかった言葉のうち、機械で見分けられるものは一覧に足す

## 画面の文（日本語と英語）

- 画面の文字、通知、エラーは、TypeScript・Rust・Kotlin とも `tr("日本語", "English")` と並べて書く（Rust で値を入れるときは `tr!`）。言語は設定で切り替わるので、定数に入れず、出すときに `tr` を呼ぶ
- 片方だけの文が残っていると、`scripts/wording/pairs.mjs` が `pnpm check` と CI を失敗させる
- 英語は直訳せず、英語のアプリで普通に使う短い言い方にする。`README.md` を変えたら `README.en.md` も直す

## 構成

| 場所 | 中身 |
|---|---|
| `adapters/` | サイトに注入するアダプタ（TypeScript）。`src/protocol.ts` がアプリとの約束の型。`fixtures/` は Rust・Kotlin のテストでも読む見本データ |
| `desktop/` | Windows 版。`src/` が枠の UI（React + Vite）、`src-tauri/` が Rust |
| `android/` | Android 版（Kotlin + Jetpack Compose）。決まりごと（ファイル名、リンクの振り分け、更新の間隔など）は Rust と同じで、`adapters/fixtures/` と `design/tokens.json` をテストで突き合わせる |
| `site/` | 使い方のサイト（Astro の Starlight、GitHub Pages）。アプリとは別にインストールする。文の書き方、画面の撮り方、公開の手順は `site/README.md`。**画面の文字や操作を変えたら、サイトの文と画像も直す** |
| `scripts/wording/` | 利用者向けの文のチェック。`rules.mjs` が使わない日本語の一覧、`pairs.mjs` が日本語と英語の抜けの検査 |
| `design/tokens.json` | 色・文字・間隔・角丸・寸法。枠の UI は CSS 変数として読む |
| `design/icon/` | アプリのアイコンの元の SVG。`app-icon-small.svg` は 32 px 以下用 |

## コマンド（リポジトリのルートで）

```powershell
pnpm install
pnpm check                                  # CI と同じ検査をまとめて回す。マージの前に必ず通す
pnpm --filter @snacchi/adapters test        # アダプタのテスト（vitest + jsdom）
pnpm --filter @snacchi/adapters build       # adapters/dist/<site>.js を作る。Rust のビルドより先に要る
pnpm --filter @snacchi/desktop build        # 枠の UI（tsc + vite build）
cd desktop; pnpm tauri dev                  # アプリを起動（先に adapters の build を走らせる）
cd desktop/src-tauri; cargo test            # Rust のテスト。IPC の TypeScript の型もここで書き出す
node desktop/scripts/build-icons.mjs        # design/icon/ から src-tauri/icons/ を作り直す
```

- Android のビルド：`android/local.properties` に `sdk.dir` と、任意で `gradle.user.home` を書き、`pnpm --filter @snacchi/adapters build` のあと `cd android; ./gradlew :app:assembleRelease`（端末に入れる版。動作確認は `assembleDebug`）。この PC では SDK・仮想スマホ・Gradle のデータを `D:\Dev\Android` に置いている（`GRADLE_USER_HOME=D:\Dev\Android\gradle`、`ANDROID_AVD_HOME=D:\Dev\Android\avd`、仮想スマホは `snacchi-phone` と、折りたたみの `snacchi-fold`）
- ビルドの順序：`adapters build` → `desktop build`（`tauri::generate_context!` が `desktop/dist` を読む）→ `cargo`。`adapters/dist/` がないと `build.rs` が止まる（アダプタを `include_str!` で埋め込むため）。CI も同じ順序
- `SNACCHI_DATA_DIR=<フォルダ>` を付けて起動すると（debug ビルドだけ）、設定とログイン状態をそのフォルダに置く。実機で確かめるときに、普段のデータを触らないため。`SNACCHI_CLIPBOARD_FILE=<ファイル>` を付けると、クリップボードの代わりにそのファイルを読む。`SNACCHI_SYNC_HOST=10.0.2.2` を付けると、「あとで見る」の同期をこの PC の中（とエミュレーター）だけで受ける。**付けずに同期をオンにすると、ファイアウォールの確認が画面に出る**（`docs/architecture.md` §4.11）

## IPC の型

- 型の持ち主は Rust（`desktop/src-tauri/src/workspace/model.rs`、`ipc.rs`）。`cargo test` が ts-rs で `desktop/src/bindings/` に TypeScript の型を書き出す。**`bindings/` は手で直さず、書き出し直してコミットする**。CI は書き出し結果とコミットのずれを検出する
- 見本 JSON（`adapters/fixtures/ipc/`）を Rust のテストが読む。型を変えたら見本も直す
- Rust の `Duration` は秒（`*_secs: u32`）、`PathBuf` は文字列で持つ

## 守ること

- サイト用の WebView には Tauri の IPC を開けない（`capabilities` に `remote` を書かない）
- アダプタの関数はすべて同期にする（`docs/architecture.md` §2.1）
