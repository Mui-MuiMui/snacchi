# リリースの手順

バージョンのタグを push すると、`.github/workflows/release.yml` が Windows の exe と署名済みの APK をビルドし、GitHub のリリースに並べます。タグの push か、手での開始でしか動きません。

## 決まりごと（アプリの自動更新が前提にする）

| 項目 | 決めたこと |
|---|---|
| バージョンの置き場所 | `desktop/src-tauri/Cargo.toml` の `version` だけ。Tauri と Android もこの値を読む |
| バージョンの形 | `x.y.z`（数字だけ。`-rc.1` のような形は使わない） |
| タグ | `v` ＋ バージョン（例：`v0.2.0`）。Cargo.toml と違うと、ビルドの前に止まる |
| Android の `versionCode` | `x × 1,000,000 ＋ y × 1,000 ＋ z`（0.2.0 なら 2000） |
| リリースのファイル | `snacchi.exe`、`snacchi.apk`、`SHA256SUMS.txt`、`THIRD-PARTY-LICENSES.txt`。名前にバージョンは入れない |
| `SHA256SUMS.txt` の形 | 1 行に `<小文字の hash>  <ファイル名>`（`sha256sum` と同じ） |

ファイル名と `SHA256SUMS.txt` の形は、Capturecard_Viewer の自動更新にそろえています。

## リリースする

1. `Cargo.toml` の `version` を上げ、`cargo check` で `Cargo.lock` にも反映する。同梱する部品が変わっていたら、`THIRD-PARTY-LICENSES.txt` も作り直す（下の「同梱部品のライセンス」）。dev にマージする
2. dev を main にマージする。**毎回、先にユーザーの許可をもらう**
3. main のコミットにタグを付けて push する（`git tag v0.2.0`、`git push origin v0.2.0`）
4. Actions の「Release」の実行ページで、署名鍵の使用を承認する（下の「署名鍵の使用を承認する」）
5. 「Release」が終わると、リリースが公開される。説明文を、使う人向けの日本語に書き換える
6. 使い方サイトのリリースノートにも、新しいバージョンを足す（`site/README.md` の「リリースノートに新しいバージョンを足す」）

リリースを作らずにビルドだけ試すときは、Actions の「Release」を、dev か main を選んで手で開始します。このときも承認が要ります。できたファイルは、実行結果の画面から 7 日間ダウンロードできます。

## 同梱部品のライセンス

`THIRD-PARTY-LICENSES.txt` は、[cargo-about](https://github.com/EmbarkStudios/cargo-about) で作ります。Rust の部品は自動で集まります。npm と Android の部品は、`desktop/src-tauri/about.hbs` に手で書きます。

```powershell
cd desktop/src-tauri; cargo about generate --locked about.hbs -o ../../THIRD-PARTY-LICENSES.txt
```

MIT での配布と合わないライセンスの部品が入ると、失敗します（許すものは `about.toml`）。

## Android の署名鍵

APK は専用の鍵（別名は `snacchi`、名前は `CN=snacchi`）で署名します。**鍵をなくすと、入っているアプリに上書きできなくなります。** 鍵ファイルとパスワードは必ずバックアップし、リポジトリには入れません。

### 鍵を作る（最初の一度だけ）

パスワードは、実行すると画面で聞かれます。`<鍵のファイル>` は、リポジトリの外の場所にします。

```powershell
keytool -genkeypair -keystore "<鍵のファイル>" -alias snacchi -keyalg RSA -keysize 4096 -validity 36500 -dname "CN=snacchi"
```

### GitHub に登録する

鍵とパスワードは、リポジトリの Secrets ではなく、Environment `release` の Secrets に置きます。承認されるまで、どのワークフローからも読めません。

先に、リポジトリの Settings → Environments で `release` を作り、次のように設定します。

| 項目 | 設定 |
|---|---|
| Required reviewers | Mui-MuiMui |
| Prevent self-review | オフ（オンにすると、自分で始めたビルドを承認できない） |
| Deployment branches and tags | ブランチの `dev` と `main`、タグの `v*` |

次に、鍵とパスワードを登録します。パスワードは、2 つ目のコマンドを実行すると聞かれます。

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("<鍵のファイル>")) | gh secret set ANDROID_KEYSTORE_BASE64 --env release --repo Mui-MuiMui/snacchi
```

```powershell
gh secret set ANDROID_KEYSTORE_PASSWORD --env release --repo Mui-MuiMui/snacchi
```

### 署名鍵の使用を承認する

「Release」は、APK を作るジョブ（android）の前で止まり、承認を待ちます。実行ページの **Review deployments** を押し、`release` にチェックを入れて **Approve and deploy** を押すと進みます。自分で始めた覚えのないビルドは、承認せずに **Reject** を押します。

承認の操作は、Claude が代わりに行います（2026-12-28 ユーザーの判断）。承認の設定は、知らない人が始めたビルドを止めるために残します。Claude が承認するのは、次の両方を満たすときだけです。

- Claude 自身が始めたビルドで、実行ページのブランチかタグとコミットが、始めたものと同じ
- リリースのビルドなら、そのリリースにユーザーの OK が出ている

どちらかを満たさないビルドが承認待ちになっていたら、承認せずにユーザーに知らせます。

### 手元のビルドでも同じ鍵を使う（任意）

`android/local.properties`（Git に入らない）に書くと、`assembleRelease` が専用の鍵で署名します。パスワードはこのファイルにそのまま残ります。書かなければ、PC のデバッグ用の鍵で署名します。

```properties
snacchi.keystore=D:/path/to/snacchi.jks
snacchi.keystore.password=...
```

### 端末のアプリを切り替える

デバッグ用の鍵で入れたアプリには、専用の鍵の APK を上書きできません。一度アンインストールしてから入れ直します。**ログインと設定は消えます。** 保存した画像と動画は残ります。

## 自動更新を手元で確かめる

本物のリリースの代わりに、手元のサーバーを見せます。**開発用（debug）のビルドだけ**で効き、指定しなければ、開発用のビルドは更新を確かめません。

サーバーは、GitHub と同じパスで次の 3 つを返します。

- `/repos/Mui-MuiMui/snacchi/releases/latest`（`tag_name` と `assets[].name` のある JSON）
- `/Mui-MuiMui/snacchi/releases/download/v<バージョン>/` の下の `snacchi.exe` か `snacchi.apk`
- 同じ場所の `SHA256SUMS.txt`

**Windows**：`pnpm tauri build --debug --no-bundle` で作った exe を別のフォルダに写し、`SNACCHI_UPDATE_ORIGIN=http://127.0.0.1:8799` と `SNACCHI_DATA_DIR` を付けて起動します。写すのは、更新が exe を置き換えるためです。

**Android**：`./gradlew "-Psnacchi.updateOrigin=http://127.0.0.1:8799" :app:assembleDebug` で作って入れ、`adb reverse tcp:8799 tcp:8799` でつなぎます。
