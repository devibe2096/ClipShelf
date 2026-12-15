# クリップシェルフ（ClipShelf）

コピーした文字と画像を残しておき、キー1つで一覧を出して、探して、貼り付けるアプリ。
Windows 版が先。Mac 版は同じコードを MacBook でビルドする（下の「Mac 版のビルド」）。

- 作り: Tauri 2（Rust ＋ TypeScript）
- 履歴はこのパソコンの中のデータベース（SQLite）だけに保存し、外には送らない
- 仮の名前。名前を変えるときは「名前を変えるとき」を参照

## できること

| 機能 | 使い方 |
| --- | --- |
| 文字・画像の履歴 | 何かをコピーすると自動で残る。同じものは重ねずに先頭へ上がる |
| 一覧と検索 | **Windows: Ctrl+Alt+V** ／ **Mac: Cmd+Shift+V**（設定で変えられる）。打つとすぐ絞り込み。空白で区切ると「全部を含む」 |
| 貼り付け | Enter（ダブルクリックでも）。元のアプリに戻って貼り付ける。Ctrl+1〜9 で上から n 番目をすぐ貼る |
| コピーだけ | Ctrl+Enter（貼り付けはしない） |
| まとめて貼り付け | Tab（または Ctrl+クリック、Shift+↑↓）で複数選んで Enter。選んだ順に、文字は区切り（改行など）でつないで1回で、画像が混ざるときは1件ずつ順に貼る |
| ピン留め | Ctrl+P。ピン留めしたものは件数の上限で消えない。「ピン留め」タブで一覧 |
| よく使う文（スニペット） | 「よく使う文」タブ。Ctrl+N で新規、Ctrl+E で直す、Enter で貼り付け。履歴の文字から「よく使う文に登録」もできる |
| 画像の中の文字で検索 | 画像を残すと、OS 標準の文字認識（Windows: Windows.Media.Ocr、Mac: Vision）で読み取り、その文字でも探せる。日本語の文字の間に入る空白は気にせず探せる |
| パスワードを残さない | パスワード管理アプリが付ける「記録しないで」の印（Windows: `ExcludeClipboardContentFromMonitorProcessing` / `CanIncludeInClipboardHistory=0`、Mac: `org.nspasteboard.ConcealedType`）があれば保存しない。さらに「保存しないアプリ」の一覧（KeePass, 1Password, Bitwarden など）からのコピーも保存しない |
| 一時停止 | トレイのメニュー「記録を一時停止」または設定 |
| 常駐 | タスクトレイ（Mac はメニューバー）にいる。ウィンドウを閉じても終わらない。終わるときはトレイの「終了」 |
| 自動起動 | 設定「パソコンを起動したら自動で始める」 |

Ctrl は Mac では Cmd。Esc で検索を消す → 選択を外す → 閉じる、の順。

## Windows 版のビルド

必要なもの（このPCには入っている）: Rust（MSVC）、Visual Studio Build Tools（C++）、Node.js 20 以上、WebView2

```powershell
cd C:\_github\dev\ClipShelf
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
```

- 段階（部品の準備 → 本体のビルド → インストール）ごとに、回る印・経過時間・いまコンパイルしている部品を1行で出す。記録は `build.log`
- できた `ClipShelf.exe` を `%LOCALAPPDATA%\Programs\ClipShelf\` に入れて起動する。動いていれば終了してから入れ替える
- 初回だけデスクトップに「クリップシェルフ」のショートカットを作る
- メモリーを使いすぎないよう、Rust の同時コンパイル数は 4（`-Jobs 2` でさらに減らせる）。LTO も使っていない
- 配布用インストーラーが欲しいときは `-Installer`（`src-tauri\target\release\bundle\nsis\` にできる）
- 初回のビルドは部品のコンパイルで 5〜10 分ほど。2回目からは 1 分前後

タスクマネージャーには「ClipShelf」の名前で出る。

### 画面を出さない動作確認

```powershell
& "$env:LOCALAPPDATA\Programs\ClipShelf\ClipShelf.exe" --selftest "$env:TEMP\clipshelf-selftest.txt"
Get-Content "$env:TEMP\clipshelf-selftest.txt"
```

使い捨てのフォルダーに別のデータベースを作って、記録・重複・検索（日本語・記号・アプリ名・OCR の空白）・絞り込み・ピン留め・件数の上限・よく使う文・まとめて貼り付け・パスワードアプリの除外・一時停止・設定の保存・ショートカットの書き方・OS の文字認識を確かめる。本物の履歴とクリップボードには触らない。
画像の文字認識まで確かめるときは `--ocr <画像.png> <含まれるはずの文字>` を付ける。

## Mac 版のビルド（MacBook で）

1. 道具を入れる（1回だけ）
   ```bash
   xcode-select --install                                   # Apple のコマンドラインツール
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # Rust
   # Node.js 20 以上（https://nodejs.org か brew install node）
   brew install gh && gh auth login                         # 非公開リポジトリを取ってくるため
   ```
2. コードを取ってくる
   ```bash
   gh repo clone devibe2096/ClipShelf && cd ClipShelf
   ```
3. ビルドして入れる
   ```bash
   bash scripts/build-mac.sh --install
   ```
   `src-tauri/target/release/bundle/macos/ClipShelf.app`（と `.dmg`）ができ、`/Applications` に入れて起動する。
   Apple Silicon と Intel の両方で使う .app が欲しいときは `rustup target add x86_64-apple-darwin aarch64-apple-darwin` のあと `npx tauri build --target universal-apple-darwin`。
4. 初回の許可
   - 署名していないので、初回は Finder で ClipShelf.app を右クリック →「開く」。だめなら `xattr -dr com.apple.quarantine /Applications/ClipShelf.app`
   - 貼り付けのキー操作に **アクセシビリティ** の許可が要る: システム設定 → プライバシーとセキュリティ → アクセシビリティ → ClipShelf をオン（「System Events を操作」の確認が出たら許可）
5. 画面を出さない動作確認
   ```bash
   /Applications/ClipShelf.app/Contents/MacOS/ClipShelf --selftest /tmp/clipshelf-selftest.txt; cat /tmp/clipshelf-selftest.txt
   ```

Mac で確かめること（Windows では確かめられない部分）: 貼り付け（osascript の Cmd+V）、パスワードの印（nspasteboard）、コピー元アプリ名、Vision の文字認識、メニューバー常駐、自動起動。

## つくり

```
src/                    画面（TypeScript、フレームワークなし）
src-tauri/src/
  lib.rs                Tauri との接続: ウィンドウ・トレイ・ショートカット・画面から呼ぶ命令
  engine.rs             中心: 記録・重複・OCR の順番待ち・貼り付けの準備（画面に依らない）
  db.rs                 SQLite（履歴・よく使う文・設定）
  clip.rs               クリップボードの読み書き・画像の変換（OSに依らない。arboard）
  settings.rs           設定と「保存しないアプリ」の判定
  selftest.rs           画面を出さない動作確認（--selftest）
  platform/
    mod.rs              OSごとの部分の決まり（ここの関数だけをほかから使う）
    win.rs              Windows: 前のウィンドウに戻す・Ctrl+V・パスワードの印・コピー元・Windows.Media.Ocr
    mac.rs              Mac: osascript で Cmd+V・nspasteboard の印・コピー元・Vision
scripts/
  build.ps1             Windows のビルド → インストール → ショートカット
  build-mac.sh          Mac のビルド
  make-shortcut.ps1     デスクトップのショートカット
```

クリップボードの変化は OS の通知で受け取る（Windows は `AddClipboardFormatListener`、clipboard-master 経由）ので、待っているあいだは CPU をほぼ使わない。

データの場所: Windows `%APPDATA%\app.clipshelf.desktop\clipshelf.db`、Mac `~/Library/Application Support/app.clipshelf.desktop/clipshelf.db`

## 今の制限

- 文字は書式なし（プレーンテキスト）で残す。太字・表などの書式やファイルのコピーは、まだ残さない
- Mac 版は未ビルド・未確認（上の「Mac で確かめること」）

## 名前を変えるとき

画面の表示名は `index.html`・`src/main.ts`・`src-tauri/src/lib.rs`（トレイ）・`scripts/make-shortcut.ps1`。
実行ファイル名・タスクマネージャーの名前は `src-tauri/tauri.conf.json` の `productName` / `mainBinaryName`。
`identifier` を変えるとデータの場所も変わる（前の履歴を引き継ぐなら、フォルダーを移す）。
