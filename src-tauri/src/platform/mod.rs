//! OSごとに違う部分。ほかのコードはここの関数だけを使う。
//!
//! 各OSのファイルは、次の関数を同じ形で用意する:
//! - `remember_foreground()`     一覧を出す前に、元のウィンドウを覚えておく
//! - `paste_to_previous()`       元のウィンドウに戻して「貼り付け」キーを送る
//! - `clipboard_is_concealed()`  パスワード管理アプリなどが「残さないで」と印を付けているか
//! - `clipboard_source_app()`    コピー元のアプリ名
//! - `is_own_clipboard()`        このアプリ自身が書いたクリップボードか
//! - `ocr_supported()` / `ocr_png()`  画像の中の文字を読む（OS標準の機能を使う）
//! - `PLATFORM`                  "windows" / "macos" / "other"

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;

#[cfg(not(any(windows, target_os = "macos")))]
mod other;
#[cfg(not(any(windows, target_os = "macos")))]
pub use other::*;
