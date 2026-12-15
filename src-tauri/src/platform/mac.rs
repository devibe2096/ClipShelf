//! macOS 用
//!
//! 余分な部品を増やさず、Mac に最初から入っている `osascript`（JavaScript for Automation）で
//! OS の機能（AppKit・Vision）を呼ぶ。MacBook でビルドして確かめること（README 参照）。
//! - 貼り付けには「アクセシビリティ」の許可が要る（システム設定 > プライバシーとセキュリティ）。

use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

pub const PLATFORM: &str = "macos";

fn run_jxa(script: &str, args: &[&str]) -> Option<String> {
    let out = Command::new("osascript")
        .arg("-l")
        .arg("JavaScript")
        .arg("-e")
        .arg(script)
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Mac ではこのアプリを隠すと、前のアプリに自動で戻るので覚えておく必要はない
pub fn remember_foreground() {}

pub fn paste_to_previous() {
    sleep(Duration::from_millis(150));
    let _ = Command::new("osascript")
        .arg("-e")
        .arg("tell application \"System Events\" to keystroke \"v\" using command down")
        .status();
}

const PASTEBOARD_INFO: &str = r#"
ObjC.import('AppKit');
var pb = $.NSPasteboard.generalPasteboard;
var types = ObjC.deepUnwrap(pb.types) || [];
var app = $.NSWorkspace.sharedWorkspace.frontmostApplication;
var concealed = types.indexOf('org.nspasteboard.ConcealedType') >= 0
  || types.indexOf('org.nspasteboard.TransientType') >= 0
  || types.indexOf('com.agilebits.onepassword') >= 0;
JSON.stringify({ app: app ? ObjC.unwrap(app.localizedName) : null, concealed: concealed });
"#;

fn pasteboard_info() -> Option<serde_json::Value> {
    let out = run_jxa(PASTEBOARD_INFO, &[])?;
    serde_json::from_str(&out).ok()
}

/// パスワード管理アプリが付ける印（nspasteboard.org の決まり）を確かめる
pub fn clipboard_is_concealed() -> bool {
    pasteboard_info()
        .and_then(|v| v.get("concealed").and_then(|c| c.as_bool()))
        .unwrap_or(false)
}

pub fn clipboard_source_app() -> Option<String> {
    pasteboard_info().and_then(|v| v.get("app").and_then(|a| a.as_str()).map(|s| s.to_string()))
}

/// Mac では判別しない（自分で書いたものは hash で見分ける）
pub fn is_own_clipboard() -> bool {
    false
}

pub fn ocr_supported() -> bool {
    true
}

const VISION_OCR: &str = r#"
ObjC.import('Vision');
ObjC.import('Foundation');
function run(argv) {
  var url = $.NSURL.fileURLWithPath(argv[0]);
  var req = $.VNRecognizeTextRequest.alloc.init;
  req.recognitionLevel = 0;
  req.usesLanguageCorrection = true;
  req.recognitionLanguages = $(['ja-JP', 'en-US']);
  var handler = $.VNImageRequestHandler.alloc.initWithURLOptions(url, $({}));
  handler.performRequestsError($([req]), null);
  var results = req.results;
  var lines = [];
  for (var i = 0; i < results.count; i++) {
    var cand = results.objectAtIndex(i).topCandidates(1);
    if (cand.count > 0) lines.push(ObjC.unwrap(cand.objectAtIndex(0).string));
  }
  return lines.join('\n');
}
"#;

/// macOS 標準の文字認識（Vision）で画像の文字を読む
pub fn ocr_png(png: &[u8]) -> Result<String, String> {
    let path = std::env::temp_dir().join(format!("clipshelf-ocr-{}.png", std::process::id()));
    std::fs::write(&path, png).map_err(|e| e.to_string())?;
    let p = path.to_string_lossy().to_string();
    let out = run_jxa(VISION_OCR, &[&p]);
    let _ = std::fs::remove_file(&path);
    out.ok_or_else(|| "文字の読み取りに失敗しました".to_string())
}
