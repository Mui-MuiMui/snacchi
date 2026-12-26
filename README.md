<p align="center">
  <img src="docs/images/hero.svg" width="800" alt="snacchi">
</p>

<p align="center">
  <b>SNS をマルチにキャッチ。</b><br>
  X・Pommu・Chiact を横に並べて見る、Windows 用のブラウザです。<br>
  SNS の API は使いません。
</p>

snacchi（すなっち）は、ブラウザで見るしかない SNS を 1 つの画面に集めます。カラムの中身は、各 SNS のサイトそのものです。いつもの見た目のまま、投稿も返信もできます。

<p align="center">
  <img src="docs/images/demo.svg" width="800" alt="X・Pommu・Chiact のカラムが並び、右クリックで画像を保存している様子">
</p>

## 中身はただのブラウザです

API でタイムラインを取ってくるクライアントアプリではありません。Windows に入っているブラウザ部品（Edge と同じ WebView2）で、サイトをそのまま開いています。

- **API キーも連携の許可も要りません**：ふだんのブラウザと同じように、各サイトのページでログインします
- **開いているページしか見ません**：裏で投稿を集めて回ることはしません。自動更新は、開いているページを更新するだけです
- **ログイン状態は自分の PC の中だけ**：snacchi のサーバーはありません

snacchi が足しているのは、カラムを並べる枠と、右クリックの「URL をコピー」「保存」、新着の印です。そのために、開いているページの中身と、そのページが受け取ったデータを PC の中で読みます。snacchi が自分で通信するのは、選んだ画像や動画を保存するときと、GitHub で新しい版を確かめて更新するときだけです。

## できること

- **並べて見る**：カラムの幅と並び順は、ドラッグで好きに変えられます。閉じても次に開いたとき元のままです
- **アカウントを使い分ける**：プロファイルごとにログインを分けて、同じ SNS の別アカウントも隣に並べられます
- **右クリックで保存する**：画像は 1 枚ずつでも、投稿の分をまとめてでも。X の動画も保存できます。ファイル名には、アカウント名と画像の ID が付きます
- **投稿の URL だけコピーする**：`?s=` のような追跡用のパラメータは付きません
- **コピーした URL を開く**：投稿の URL をコピーして押すだけで、その SNS のカラムで開きます
- **自動で更新する**：1 分・5 分・15 分ごとから、カラムごとに選べます。下へ読み進めている間と、書きかけの文がある間は待ちます
- **新着を知らせる**：カラムに印が付きます。Windows の通知も出せます。Pommu と Chiact は、自動更新をオンにすると分かるようになります
- **メモリを節約する**：しばらく見ていないカラムは休ませます。自動更新か通知を使うカラムは動き続けます

| SNS | 見る | URL のコピー | 画像の保存 | 動画の保存 |
|---|:-:|:-:|:-:|:-:|
| X | ○ | ○ | ○ | ○ |
| Pommu | ○ | ○ | ○（PNG に変換） | – |
| Chiact | ○ | ○ | ○（PNG に変換） | – |

Android 版もあります（Android 12 以降）。折りたたみ端末では、開くとカラムが横に並び、閉じると 1 カラムになります。

## はじめかた

[リリースのページ](https://github.com/Mui-MuiMui/snacchi/releases/latest)からダウンロードします。

- **Windows**：`snacchi.exe` を好きなフォルダに置いて起動します。インストールは要りません
- **Android**：`snacchi.apk` を開いて入れます。初回は、ダウンロードに使ったアプリからのインストールを許可してください

起動したら「＋」でサイトを選び、カラムの中でログインしてください。新しい版が出ると、更新ボタンが出ます。

## 自分でビルドする

[Node.js](https://nodejs.org/) 22 以上、[pnpm](https://pnpm.io/)、[Rust](https://www.rust-lang.org/ja/tools/install) が要ります。

```powershell
pnpm install
cd desktop
pnpm tauri build --no-bundle
```

`desktop/src-tauri/target/release/snacchi.exe` ができます。Android 版のビルドは [CLAUDE.md](CLAUDE.md) にあります。

## データの置き場所

| 中身 | 場所 |
|---|---|
| カラムの並びと設定 | `%APPDATA%\app.snacchi` |
| ログイン状態 | `%LOCALAPPDATA%\app.snacchi` |
| 保存した画像と動画 | ピクチャの `snacchi`（設定で変えられます） |

## 開発する人へ

Tauri v2（Rust）と React で作っています。サイトごとの違いは、TypeScript のアダプタにまとめています。

- [要件](docs/requirements.md)
- [設計](docs/architecture.md)
- [コマンドと決まりごと](CLAUDE.md)

## ライセンス

[MIT License](LICENSE) です。同梱している部品のライセンスは [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt) にあります。

---

snacchi は個人で作っている非公式のアプリで、各 SNS の運営元とは関係ありません。保存した作品は、各サイトの規約と作者の意向に沿って扱ってください。
