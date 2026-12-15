//! アプリの中心。履歴を残す・文字を読み取る・貼り付ける。画面（Tauri）とは切り離してあるので、
//! 画面を出さない動作確認（--selftest）からもそのまま使える。

use crate::clip::{self, Captured};
use crate::db::{Db, NewItem};
use crate::platform;
use crate::settings::{self, Settings};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 何かが変わったことを画面に知らせる口（Tauri のイベントにつなぐ）
pub type Notify = Arc<dyn Fn(&str) + Send + Sync>;

pub struct Core {
    pub db: Mutex<Db>,
    pub settings: Mutex<Settings>,
    pub paused: AtomicBool,
    pub data_dir: PathBuf,
    /// 自分で書いたクリップボードの中身（記録しないため）
    skip_hash: Mutex<Option<String>>,
    ocr_tx: Mutex<Option<Sender<i64>>>,
    pub ocr_pending: AtomicUsize,
    notify: Mutex<Option<Notify>>,
}

#[derive(Debug, PartialEq)]
pub enum IngestResult {
    Added(i64),
    Bumped(i64),
    Skipped(&'static str),
}

impl Core {
    pub fn open(data_dir: &Path) -> Result<Arc<Core>, String> {
        std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
        let db = Db::open(&data_dir.join("clipshelf.db")).map_err(|e| e.to_string())?;
        let settings = db
            .get_kv("settings")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .unwrap_or_default()
            .sanitized();
        Ok(Arc::new(Core {
            db: Mutex::new(db),
            settings: Mutex::new(settings),
            paused: AtomicBool::new(false),
            data_dir: data_dir.to_path_buf(),
            skip_hash: Mutex::new(None),
            ocr_tx: Mutex::new(None),
            ocr_pending: AtomicUsize::new(0),
            notify: Mutex::new(None),
        }))
    }

    pub fn set_notify(&self, f: Notify) {
        *self.notify.lock().unwrap() = Some(f);
    }

    pub fn emit(&self, what: &str) {
        let f = self.notify.lock().unwrap().clone();
        if let Some(f) = f {
            f(what);
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn save_settings(&self, s: Settings) -> Result<Settings, String> {
        let s = s.sanitized();
        let json = serde_json::to_string(&s).map_err(|e| e.to_string())?;
        self.db.lock().unwrap().set_kv("settings", &json).map_err(|e| e.to_string())?;
        *self.settings.lock().unwrap() = s.clone();
        let _ = self.db.lock().unwrap().prune(s.max_items);
        if s.ocr_enabled {
            self.queue_pending_ocr();
        }
        Ok(s)
    }

    /// クリップボードが変わったときに呼ばれる
    pub fn on_clipboard_change(&self) -> IngestResult {
        if self.paused.load(Ordering::SeqCst) {
            return IngestResult::Skipped("一時停止中");
        }
        if platform::is_own_clipboard() {
            return IngestResult::Skipped("自分で書いたもの");
        }
        let s = self.settings();
        if s.ignore_concealed && platform::clipboard_is_concealed() {
            return IngestResult::Skipped("記録しない印あり");
        }
        let source = platform::clipboard_source_app();
        if settings::is_excluded(&s.excluded_apps, source.as_deref()) {
            return IngestResult::Skipped("除外アプリ");
        }
        match clip::read_clipboard(s.capture_images) {
            Some(c) => self.ingest(c, source),
            None => IngestResult::Skipped("中身なし"),
        }
    }

    /// 読み取った中身を保存する
    pub fn ingest(&self, captured: Captured, source_app: Option<String>) -> IngestResult {
        let s = self.settings();
        let item = match captured {
            Captured::Text(text) => NewItem {
                kind: "text",
                hash: clip::hash_text(&text),
                text: Some(text),
                image: None,
                thumb: None,
                width: None,
                height: None,
                source_app,
            },
            Captured::Image {
                png,
                thumb,
                width,
                height,
                hash,
            } => NewItem {
                kind: "image",
                text: None,
                image: Some(png),
                thumb: Some(thumb),
                width: Some(width as i64),
                height: Some(height as i64),
                hash,
                source_app,
            },
        };
        {
            let mut skip = self.skip_hash.lock().unwrap();
            if skip.as_deref() == Some(item.hash.as_str()) {
                *skip = None;
                return IngestResult::Skipped("自分で書いたもの");
            }
        }
        let is_image = item.kind == "image";
        let res = {
            let db = self.db.lock().unwrap();
            let r = db.upsert(&item, now_ms());
            if r.is_ok() {
                let _ = db.prune(s.max_items);
            }
            r
        };
        match res {
            Ok((id, true)) => {
                if is_image && s.ocr_enabled {
                    self.queue_ocr(id);
                }
                self.emit("history");
                IngestResult::Added(id)
            }
            Ok((id, false)) => {
                self.emit("history");
                IngestResult::Bumped(id)
            }
            Err(_) => IngestResult::Skipped("保存に失敗"),
        }
    }

    // ---- 文字の読み取り（OCR） ----

    /// 読み取り係を別スレッドで動かす
    pub fn start_ocr_worker(self: &Arc<Self>) {
        let (tx, rx) = channel::<i64>();
        *self.ocr_tx.lock().unwrap() = Some(tx);
        let core = Arc::clone(self);
        std::thread::Builder::new()
            .name("clipshelf-ocr".into())
            .spawn(move || {
                for id in rx {
                    core.run_ocr(id);
                    core.ocr_pending.fetch_sub(1, Ordering::SeqCst);
                    core.emit("history");
                }
            })
            .ok();
        self.queue_pending_ocr();
    }

    fn queue_ocr(&self, id: i64) {
        if let Some(tx) = self.ocr_tx.lock().unwrap().as_ref() {
            if tx.send(id).is_ok() {
                self.ocr_pending.fetch_add(1, Ordering::SeqCst);
                self.emit("ocr");
            }
        }
    }

    fn queue_pending_ocr(&self) {
        if !platform::ocr_supported() {
            return;
        }
        let ids = self.db.lock().unwrap().pending_ocr().unwrap_or_default();
        for id in ids {
            self.queue_ocr(id);
        }
    }

    pub fn run_ocr(&self, id: i64) {
        if !self.settings().ocr_enabled {
            return;
        }
        let png = match self.db.lock().unwrap().get_image(id) {
            Ok(Some(p)) => p,
            _ => return,
        };
        let text = clip::prepare_for_ocr(&png).and_then(|p| platform::ocr_png(&p).ok());
        let _ = self.db.lock().unwrap().set_ocr(id, text.as_deref());
    }

    // ---- 貼り付け ----

    /// 選んだもの（1件または複数）をクリップボードに入れる。複数で文字だけなら区切りでつなぐ。
    /// 戻り値は「貼り付けキーを何回送るか」の中身リスト。
    pub fn prepare_paste(&self, ids: &[i64]) -> Result<Vec<PastePart>, String> {
        let s = self.settings();
        let db = self.db.lock().unwrap();
        let mut parts = Vec::new();
        for &id in ids {
            if let Some(c) = db.get_content(id).map_err(|e| e.to_string())? {
                if c.kind == "image" {
                    if let Some(img) = c.image {
                        parts.push(PastePart::Image(img));
                    }
                } else if let Some(t) = c.text {
                    parts.push(PastePart::Text(t));
                }
            }
            let _ = db.touch(id, now_ms());
        }
        drop(db);
        if parts.is_empty() {
            return Err("貼り付けるものがありません".into());
        }
        // 文字だけなら1回で貼る
        if parts.len() > 1 && parts.iter().all(|p| matches!(p, PastePart::Text(_))) {
            let joined = parts
                .iter()
                .filter_map(|p| match p {
                    PastePart::Text(t) => Some(t.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(s.separator());
            return Ok(vec![PastePart::Text(joined)]);
        }
        Ok(parts)
    }

    /// この中身は自分で書いたので、次に見張りが拾っても記録しない
    pub fn mark_self_written(&self, hash: String) {
        *self.skip_hash.lock().unwrap() = Some(hash);
    }

    /// クリップボードに書く（自分で書いたものは履歴に重ねて記録しない）
    pub fn write_part(&self, part: &PastePart) -> Result<(), String> {
        match part {
            PastePart::Text(t) => {
                *self.skip_hash.lock().unwrap() = Some(clip::hash_text(t));
                clip::write_text(t)
            }
            PastePart::Image(png) => {
                *self.skip_hash.lock().unwrap() = None;
                clip::write_png(png)
            }
        }
    }
}

pub enum PastePart {
    Text(String),
    Image(Vec<u8>),
}

/// クリップボードの変化を見張る（OSの通知を使う。Windows は AddClipboardFormatListener）
pub fn start_monitor(core: Arc<Core>) {
    use clipboard_master::{CallbackResult, ClipboardHandler, Master};
    struct Handler(Arc<Core>);
    impl ClipboardHandler for Handler {
        fn on_clipboard_change(&mut self) -> CallbackResult {
            let _ = self.0.on_clipboard_change();
            CallbackResult::Next
        }
        fn on_clipboard_error(&mut self, _error: std::io::Error) -> CallbackResult {
            CallbackResult::Next
        }
    }
    std::thread::Builder::new()
        .name("clipshelf-monitor".into())
        .spawn(move || {
            if let Ok(mut m) = Master::new(Handler(core)) {
                let _ = m.run();
            }
        })
        .ok();
}
