//! 画面を出さない動作確認。
//!
//!   ClipShelf.exe --selftest <結果ファイル> [--ocr <画像.png> <含まれるはずの文字>]
//!
//! 使い捨てのフォルダーにデータベースを作って試す。本物の履歴とクリップボードには触らない。

use crate::clip::{self, Captured};
use crate::engine::{Core, IngestResult, PastePart};
use crate::platform;
use crate::settings::{self, Settings};
use std::fmt::Write as _;
use std::path::PathBuf;

struct Report {
    out: String,
    ok: usize,
    ng: usize,
}

impl Report {
    fn check(&mut self, name: &str, pass: bool, detail: impl std::fmt::Display) {
        if pass {
            self.ok += 1;
            let _ = writeln!(self.out, "OK  {name}");
        } else {
            self.ng += 1;
            let _ = writeln!(self.out, "NG  {name} … {detail}");
        }
    }
}

fn text(s: &str) -> Captured {
    Captured::Text(s.to_string())
}

fn sample_image(w: u32, h: u32, seed: u8) -> Captured {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(&[(x % 256) as u8, (y % 256) as u8, seed, 255]);
        }
    }
    let hash = clip::hash_image(w, h, &rgba);
    let (png, thumb) = clip::encode_image(w, h, &rgba).expect("encode");
    Captured::Image {
        png,
        thumb,
        width: w,
        height: h,
        hash,
    }
}

pub fn run(args: &[String]) -> i32 {
    let out_path = args
        .iter()
        .position(|a| a == "--selftest")
        .and_then(|i| args.get(i + 1))
        .filter(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("clipshelf-selftest.txt"));
    let ocr = args
        .iter()
        .position(|a| a == "--ocr")
        .and_then(|i| Some((args.get(i + 1)?.clone(), args.get(i + 2)?.clone())));

    let mut r = Report {
        out: String::new(),
        ok: 0,
        ng: 0,
    };
    let started = std::time::Instant::now();
    let dir = std::env::temp_dir().join(format!("clipshelf-selftest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        tests(&mut r, &dir, ocr.as_ref());
    }));
    if let Err(p) = result {
        let msg = p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        r.check("途中で止まらない", false, msg);
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = writeln!(
        r.out,
        "RESULT: {} OK / {} NG  ({:.1}秒)",
        r.ok,
        r.ng,
        started.elapsed().as_secs_f64()
    );
    let _ = std::fs::write(&out_path, &r.out);
    println!("{}", r.out);
    if r.ng == 0 {
        0
    } else {
        1
    }
}

fn tests(r: &mut Report, dir: &std::path::Path, ocr: Option<&(String, String)>) {
    let core = Core::open(dir).expect("データベースを開く");
    r.check("データベースを作れる", dir.join("clipshelf.db").exists(), "ファイルがない");

    // 文字
    let a = core.ingest(text("こんにちは 世界 hello"), Some("notepad".into()));
    r.check("文字を記録できる", matches!(a, IngestResult::Added(_)), format!("{a:?}"));
    let b = core.ingest(text("こんにちは 世界 hello"), Some("notepad".into()));
    r.check("同じ文字は重ねず先頭に上げる", matches!(b, IngestResult::Bumped(_)), format!("{b:?}"));
    core.ingest(text("100% 割引_コード"), Some("chrome".into()));

    // 画像
    let img = core.ingest(sample_image(320, 120, 7), Some("SnippingTool".into()));
    r.check("画像を記録できる", matches!(img, IngestResult::Added(_)), format!("{img:?}"));

    let db = core.db.lock().unwrap();
    let all = db.list("", "all", 100, 0).unwrap();
    r.check("一覧に3件ある", all.len() == 3, all.len());
    r.check("新しい順に並ぶ", all.first().map(|i| i.kind.as_str()) == Some("image"), "先頭が画像でない");
    let image_item = all.iter().find(|i| i.kind == "image");
    r.check(
        "画像に小さな見本がある",
        image_item.and_then(|i| i.thumb.as_ref()).map(|t| t.starts_with("data:image/png;base64,")) == Some(true),
        "thumb なし",
    );
    r.check(
        "画像の大きさを覚えている",
        image_item.map(|i| (i.width, i.height)) == Some((Some(320), Some(120))),
        "大きさ違い",
    );
    let hits = db.list("世界", "all", 100, 0).unwrap();
    r.check("日本語で検索できる", hits.len() == 1, hits.len());
    let hits = db.list("HELLO こんにちは", "all", 100, 0).unwrap();
    r.check("複数の言葉・大文字小文字を無視して検索", hits.len() == 1, hits.len());
    let hits = db.list("100%", "all", 100, 0).unwrap();
    r.check("記号 % を含む検索", hits.len() == 1, hits.len());
    let hits = db.list("_", "all", 100, 0).unwrap();
    r.check("記号 _ を含む検索", hits.len() == 1, hits.len());
    let hits = db.list("chrome", "all", 100, 0).unwrap();
    r.check("コピー元アプリ名で検索", hits.len() == 1, hits.len());
    let hits = db.list("", "image", 100, 0).unwrap();
    r.check("画像だけに絞る", hits.len() == 1, hits.len());
    let hits = db.list("", "text", 100, 0).unwrap();
    r.check("文字だけに絞る", hits.len() == 2, hits.len());
    r.check(
        "画像は文字読み取り待ちになる",
        db.pending_ocr().unwrap().len() == 1,
        "pending_ocr が1件でない",
    );

    // OCR の結果で検索（日本語OCRの「文字の間の空白」を気にしない）
    let img_id = image_item.unwrap().id;
    db.set_ocr(img_id, Some("請 求 書 番号 A-123")).unwrap();
    let hits = db.list("請求書", "all", 100, 0).unwrap();
    r.check("画像の中の文字で検索（空白入りでも）", hits.len() == 1, hits.len());

    // ピン留めと件数の上限
    let pinned_id = all.last().unwrap().id;
    db.set_pinned(pinned_id, true).unwrap();
    drop(db);
    for i in 0..30 {
        core.ingest(text(&format!("たくさんの履歴 {i}")), None);
    }
    let db = core.db.lock().unwrap();
    db.prune(10).unwrap();
    let all = db.list("", "all", 100, 0).unwrap();
    r.check("上限を超えた古いものを消す", all.len() == 11, all.len());
    r.check("ピン留めは消えない", all.iter().any(|i| i.id == pinned_id && i.pinned), "ピンが消えた");
    let pins = db.list("", "pinned", 100, 0).unwrap();
    r.check("ピン留めだけに絞る", pins.len() == 1, pins.len());
    let n = db.clear_unpinned().unwrap();
    r.check("履歴を消してもピンは残る", n == 10 && db.count().unwrap() == 1, n);

    // スニペット
    let sid = db.save_snippet(None, "あいさつ", "いつもお世話になっております。", 1).unwrap();
    db.save_snippet(None, "住所", "東京都", 2).unwrap();
    let s = db.list_snippets("お世話").unwrap();
    r.check("よく使う文を登録・検索できる", s.len() == 1 && s[0].id == sid, s.len());
    db.save_snippet(Some(sid), "あいさつ", "本日はありがとうございます。", 3).unwrap();
    r.check(
        "よく使う文を直せる",
        db.get_snippet(sid).unwrap().map(|s| s.body) == Some("本日はありがとうございます。".into()),
        "直っていない",
    );
    db.delete_snippet(sid).unwrap();
    r.check("よく使う文を消せる", db.list_snippets("").unwrap().len() == 1, "消えていない");
    drop(db);

    // まとめて貼り付け
    let a = core.ingest(text("一行目"), None);
    let b = core.ingest(text("二行目"), None);
    let ids: Vec<i64> = [a, b]
        .iter()
        .filter_map(|x| match x {
            IngestResult::Added(id) => Some(*id),
            _ => None,
        })
        .collect();
    let parts = core.prepare_paste(&ids).unwrap();
    let joined = match parts.as_slice() {
        [PastePart::Text(t)] => t.clone(),
        _ => String::new(),
    };
    let sep = core.settings().separator().to_string();
    r.check("文字をまとめて貼り付け（区切りでつなぐ）", joined == format!("一行目{sep}二行目"), &joined);
    let img2 = match core.ingest(sample_image(40, 40, 99), None) {
        IngestResult::Added(id) => id,
        _ => 0,
    };
    let parts = core.prepare_paste(&[ids[0], img2]).unwrap();
    r.check("文字と画像はひとつずつ順に貼る", parts.len() == 2, parts.len());

    // 自分で書いたものは記録しない
    core.mark_self_written(clip::hash_text("自分で書いた文"));
    let x = core.ingest(text("自分で書いた文"), None);
    r.check("自分で書いたものは記録しない", x == IngestResult::Skipped("自分で書いたもの"), format!("{x:?}"));

    // パスワード管理アプリ
    let ex = Settings::default().excluded_apps;
    r.check("KeePassXC.exe は除外", settings::is_excluded(&ex, Some("KeePassXC.exe")), "");
    r.check("1Password は除外", settings::is_excluded(&ex, Some("1password")), "");
    r.check("Proton Pass は除外（空白の違いを無視）", settings::is_excluded(&ex, Some("ProtonPass.exe")), "");
    r.check("notepad は除外しない", !settings::is_excluded(&ex, Some("notepad.exe")), "");
    r.check("名前が分からないときは除外しない", !settings::is_excluded(&ex, None), "");

    // 一時停止
    core.paused.store(true, std::sync::atomic::Ordering::SeqCst);
    let p = core.on_clipboard_change();
    r.check("一時停止中は記録しない", p == IngestResult::Skipped("一時停止中"), format!("{p:?}"));
    core.paused.store(false, std::sync::atomic::Ordering::SeqCst);

    // 設定の保存
    let mut s = core.settings();
    s.max_items = 3;
    s.excluded_apps.push("  MyVault  ".into());
    let saved = core.save_settings(s).unwrap();
    r.check("設定を保存すると上限で整理", core.db.lock().unwrap().count().unwrap() <= 3 + 1, "多すぎる");
    r.check("設定の除外名の空白を取る", saved.excluded_apps.iter().any(|e| e == "MyVault"), "");
    drop(core);
    let core2 = Core::open(dir).unwrap();
    r.check("設定が次回も残る", core2.settings().max_items == 10, core2.settings().max_items);

    // ショートカットの書き方
    use tauri_plugin_global_shortcut::Shortcut;
    for k in ["Ctrl+Alt+V", "Cmd+Shift+V", "CommandOrControl+Shift+Space", "Alt+Shift+C"] {
        r.check(&format!("ショートカット {k} を読める"), k.parse::<Shortcut>().is_ok(), "読めない");
    }

    // OCR の単語つなぎ
    let w = |v: &[&str]| clip::join_words(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    r.check("日本語の単語は空白なしでつなぐ", w(&["請", "求", "書"]) == "請求書", w(&["請", "求", "書"]));
    r.check("英語の単語は空白でつなぐ", w(&["Hello", "World"]) == "Hello World", w(&["Hello", "World"]));

    // OS 標準の OCR
    r.check(
        &format!("この OS で文字読み取りが使える（{}）", platform::PLATFORM),
        platform::ocr_supported(),
        "OCR エンジンがない（言語パックを確認）",
    );
    if let Some((path, expected)) = ocr {
        let png = std::fs::read(path).expect("OCR 用の画像を読む");
        let prepared = clip::prepare_for_ocr(&png).expect("画像を整える");
        let t0 = std::time::Instant::now();
        let got = platform::ocr_png(&prepared);
        let secs = t0.elapsed().as_secs_f64();
        let got_s = got.clone().unwrap_or_else(|e| format!("失敗: {e}"));
        let flat: String = got_s.chars().filter(|c| !c.is_whitespace()).collect();
        let want: String = expected.chars().filter(|c| !c.is_whitespace()).collect();
        r.check(
            &format!("画像の文字を読める（{secs:.1}秒）"),
            flat.contains(&want),
            format!("読めた文字: {got_s:?}"),
        );
        // 記録 → 読み取り → 検索 の流れ
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        let (w, h) = img.dimensions();
        let rgba = img.into_raw();
        let hash = clip::hash_image(w, h, &rgba);
        let (png2, thumb) = clip::encode_image(w, h, &rgba).unwrap();
        let mut s = core2.settings();
        s.ocr_enabled = true;
        s.max_items = 100;
        core2.save_settings(s).unwrap();
        if let IngestResult::Added(id) = core2.ingest(
            Captured::Image {
                png: png2,
                thumb,
                width: w,
                height: h,
                hash,
            },
            None,
        ) {
            core2.run_ocr(id);
            let hits = core2.db.lock().unwrap().list(&expected, "image", 10, 0).unwrap();
            r.check("記録した画像を中の文字で探せる", hits.iter().any(|i| i.id == id), hits.len());
        } else {
            r.check("記録した画像を中の文字で探せる", false, "記録できない");
        }
    }
}
