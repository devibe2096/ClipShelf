> **試作品**です。作りかけで、動作や仕様は予告なく変わります。

# クリップシェルフ（ClipShelf）

コピーした文字と画像をためておいて、ショートカットキーで一覧を出し、探して貼り付けるアプリです。Windows 用。Mac 版は同じコードを MacBook でビルドします（下の「Mac 版のビルド」）。

![履歴の画面](docs/images/history.png)

履歴はこのパソコンの中のデータベースに保存するだけで、外には送りません。

## 起動のしかた

1. デスクトップの「クリップシェルフ」のショートカットをダブルクリックします。実行ファイルは `%LOCALAPPDATA%\Programs\ClipShelf\ClipShelf.exe` です。
2. 起動しても窓は出ません。画面右下のタスクトレイに小さなアイコンが出るだけです。これで動いています。
3. 窓を出すには Ctrl+Alt+V を押します。トレイのアイコンをクリックしても出ます。

窓を閉じても終了しません。トレイに残ったまま、コピーの記録を続けます。終わるときはトレイのアイコンを右クリックして「終了」を選びます。

パソコンの起動と同時に始めたいときは、設定の「パソコンを起動したら自動で始める」にチェックを入れて保存します（初期状態はオフ）。

二重に起動した場合は、2つ目は起動せず、動いている方の窓が出ます。

## 使い方の流れ

1. ふだんどおり、文字や画像をコピーします（Ctrl+C）。何もしなくても履歴に入ります。
2. 貼り付けたいアプリで文字を入れる場所を選び、Ctrl+Alt+V で窓を出します。
3. 上下キーで選ぶか、検索欄に文字を打って絞り込みます。窓が出た直後は検索欄に入力できます。
4. Enter を押します。窓が閉じて元のアプリに戻り、選んだものが貼り付きます。ダブルクリックでも同じです。

履歴の上から9件には行の左に 1〜9 の数字が出ています。窓を開いたまま Ctrl+数字 を押すと、その番号のものをすぐ貼り付けます。

窓の外をクリックするか、Esc を押すと閉じます。Esc は、検索欄に文字があれば消す、複数選択があれば外す、どちらも無ければ閉じる、の順に働きます。

## 主な操作

履歴・ピン留めの画面で使うキーです（Mac では Ctrl が Cmd）。

| キー | 動き |
| --- | --- |
| Ctrl+Alt+V | 窓を出す・隠す（Mac は Cmd+Shift+V）。設定で変えられます |
| 上下キー / PageUp・PageDown | 選ぶ行を動かす（PageUp・PageDown は8件ずつ） |
| Enter | 選んだものを貼り付ける |
| Ctrl+Enter | 貼り付けず、クリップボードに入れるだけ |
| Ctrl+1 〜 Ctrl+9 | 上から n 番目をすぐ貼り付ける |
| Tab | いまの行に印を付けて次の行へ（複数選択） |
| Shift+上下キー | 動きながら印を付ける |
| Ctrl+P | ピン留めする・外す |
| Ctrl+D | 選んだ1件を削除する |
| Ctrl+Tab | 履歴 → ピン留め → よく使う文 → 設定 の順にタブを切り替える（Shift を足すと逆順） |
| Esc | 検索を消す → 選択を外す → 窓を閉じる |

マウスでは、行をクリックで選び、ダブルクリックで貼り付け、Ctrl+クリックで複数選択、Shift+クリックで範囲選択ができます。右側のボタン（貼り付け、コピーだけ、ピン留め、削除）も使えます。

### 探す

検索欄に打つと、打つそばから絞り込まれます。空白で区切ると、すべての語を含むものだけが残ります。「すべて／文字／画像」のボタンで種類も絞れます。コピー元のアプリ名でも探せます。

画像は、読み取れた文字でも探せます（下の「画像の文字」）。

![検索したところ](docs/images/search.png)

### 複数をまとめて貼る

1. Tab を押して、貼りたい行に印を付けていきます（Shift+上下キーでも付きます）。印の付いた行は橙色になり、選んだ順に番号が出ます。
2. 右上に「2件を選択中」のように出ます。
3. Enter を押すと、選んだ順に貼り付けます。

文字だけなら、設定の「区切り」（改行・空白・タブ・なし）でつないで1回で貼ります。画像が混ざっているときは、1件ずつ順に貼ります。

![2件に印を付けたところ](docs/images/multi-select.png)

### ピン留め

よく使うものを選んで Ctrl+P を押すと、行に「ピン」と出ます。ピン留めしたものは、件数の上限を超えても消えません。「ピン留め」タブには、ピン留めしたものだけが並びます。もう一度 Ctrl+P で外れます。

![ピン留めタブ](docs/images/pinned.png)

### よく使う文（スニペット）

あいさつやメールアドレスなど、何度も打つ文を登録しておく場所です。

1. 「よく使う文」タブを開き、Ctrl+N で新しく作ります。名前（空なら本文の1行目）と本文を入れて、Ctrl+S で保存します。
2. 登録したものを選んで Enter を押すと、貼り付けます。Ctrl+E で直せます。
3. 履歴の文字から作るには、履歴で行を選び、右側の「よく使う文に登録」を押します。

![よく使う文のタブ](docs/images/snippets.png)

## 画面の説明

履歴の画面（上の画像）です。

1. 左上の「クリップシェルフ」と並ぶ入力欄が検索欄です。ここをドラッグすると窓を動かせます（枠のない窓なので、上の帯をつかみます）。
2. 右上の「履歴／ピン留め／よく使う文／設定」がタブです。
3. その下の「すべて／文字／画像」は、履歴の種類の絞り込みです。
4. 左の一覧が履歴です。新しい順で、上の行が最新です。各行に、先頭の数字、内容、コピー元のアプリ名、経過時間が出ます。画像は縮小画像と大きさが出ます。
5. 右側は、選んでいる行の中身です。上にボタン（貼り付け・コピーだけ・ピン留め・よく使う文に登録・削除）、その下にコピー元・日時・文字数、その下に全文か画像が出ます。
6. 一番下の左に履歴の件数と、記録の一時停止中などの状態、右に使えるキーの案内が出ます。

### 設定

![設定の画面](docs/images/settings.png)

右上の「設定」タブで開きます。変えたら左下の「保存」を押します。

- 一覧を出すキー: 欄をクリックしてから、使いたいキーの組み合わせを押します。Ctrl や Alt などと文字キーを一緒に押します（F キーだけは単独でも可）。
- パソコンを起動したら自動で始める: 起動時にトレイに常駐します。
- 残しておく件数: 初期値は1000。ピン留めは数えません。
- 画像も残す、画像の中の文字を読み取って探せるようにする、記録を一時停止する。
- 文字をまとめるときの区切り: 複数まとめて貼るときの区切りです。
- パスワード管理アプリが「残さないで」と印を付けたコピーは保存しない。
- このアプリからのコピーは保存しない: 1行に1つ、アプリの実行ファイル名を書きます。履歴の「コピー元」に出る名前を書けば確実です。
- 「ピン留め以外の履歴を全部消す」: 1回押すと表示が変わり、3秒以内にもう一度押すと消えます。

この画面の画像は、架空のサンプルデータで描いたものです。

## 画像の文字

画像をコピーすると、Windows 標準の文字認識で中の文字を読み取ります。読み取りが終わるまでは行に「文字を読み取り中…」と出て、窓の下に残りの件数が出ます。読み取れた文字は右側に表示され、検索にも使われます。

## 困ったとき

- 窓が出ない: タスクトレイにアイコンがあるか見ます（隠れているときは ^ を押して探します）。無ければ、デスクトップのショートカットでもう一度起動します。
- Ctrl+Alt+V が別のアプリと重なっている: トレイのアイコンから「履歴を開く」を選び、設定で別のキーにします。
- コピーしたのに入らない: トレイのメニューの「記録を一時停止」にチェックが入っていないか見ます。パスワード管理アプリなど「保存しないアプリ」からのコピーも入りません。
- トレイのアイコンを右クリックすると「履歴を開く」「よく使う文」「記録を一時停止」「設定」「終了」が出ます。

## 履歴の保存場所

Windows: `%APPDATA%\app.clipshelf.desktop\clipshelf.db`。Mac: `~/Library/Application Support/app.clipshelf.desktop/clipshelf.db`。

## 機能の詳細（一覧）

| 機能 | 使い方 |
| --- | --- |
| 文字・画像の履歴 | 何かをコピーすると自動で残る。同じものは重ねずに先頭へ上がる |
| 一覧と検索 | Windows: Ctrl+Alt+V ／ Mac: Cmd+Shift+V（設定で変えられる）。打つとすぐ絞り込み。空白で区切ると「全部を含む」 |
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

# 開発者向け

- 作り: Tauri 2（Rust ＋ TypeScript）
- 仮の名前。名前を変えるときは「名前を変えるとき」を参照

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
   - 貼り付けのキー操作に アクセシビリティ の許可が要る: システム設定 → プライバシーとセキュリティ → アクセシビリティ → ClipShelf をオン（「System Events を操作」の確認が出たら許可）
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
