//! 設定。データベースの kv 表に JSON で入れる。

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// 一覧を出すキー（例: "Ctrl+Alt+V"、Mac は "Cmd+Shift+V"）
    pub hotkey: String,
    /// 残しておく件数（ピン留めは数えない・消さない）
    pub max_items: i64,
    /// 画像も残すか
    pub capture_images: bool,
    /// 画像の中の文字を読み取って検索できるようにするか
    pub ocr_enabled: bool,
    /// パスワード管理アプリなどが「残さないで」と印を付けたコピーは保存しない
    pub ignore_concealed: bool,
    /// このアプリからのコピーは保存しない（実行ファイル名。.exe は省いてよい）
    pub excluded_apps: Vec<String>,
    /// パソコン起動時に開始する
    pub autostart: bool,
    /// まとめて貼り付けるときの区切り: "newline" | "space" | "none" | "tab"
    pub join_separator: String,
}

pub const DEFAULT_EXCLUDED: &[&str] = &[
    "KeePass",
    "KeePassXC",
    "1Password",
    "Bitwarden",
    "Dashlane",
    "Enpass",
    "LastPass",
    "NordPass",
    "RoboForm",
    "Keeper",
    "Proton Pass",
    "Keychain Access",
    "Passwords",
];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            hotkey: default_hotkey().to_string(),
            max_items: 1000,
            capture_images: true,
            ocr_enabled: true,
            ignore_concealed: true,
            excluded_apps: DEFAULT_EXCLUDED.iter().map(|s| s.to_string()).collect(),
            autostart: false,
            join_separator: "newline".into(),
        }
    }
}

pub fn default_hotkey() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd+Shift+V"
    } else {
        "Ctrl+Alt+V"
    }
}

impl Settings {
    pub fn separator(&self) -> &'static str {
        match self.join_separator.as_str() {
            "space" => " ",
            "none" => "",
            "tab" => "\t",
            _ => {
                if cfg!(windows) {
                    "\r\n"
                } else {
                    "\n"
                }
            }
        }
    }

    pub fn sanitized(mut self) -> Self {
        self.max_items = self.max_items.clamp(10, 100_000);
        self.excluded_apps = self
            .excluded_apps
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if self.hotkey.trim().is_empty() {
            self.hotkey = default_hotkey().into();
        }
        self
    }
}

fn normalize_app(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    stem.replace([' ', '-', '_'], "")
}

/// コピー元のアプリが除外リストに入っているか（大文字小文字・.exe・空白の違いは気にしない）
pub fn is_excluded(excluded: &[String], app: Option<&str>) -> bool {
    let Some(app) = app else { return false };
    let a = normalize_app(app);
    if a.is_empty() {
        return false;
    }
    excluded.iter().any(|e| {
        let e = normalize_app(e);
        !e.is_empty() && a == e
    })
}
