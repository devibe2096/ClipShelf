//! クリップボードの読み書きと、画像の変換（OSに依らない部分）

use arboard::{Clipboard, ImageData};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::io::Cursor;
use std::thread::sleep;
use std::time::Duration;

/// 1件のテキストとして残す上限（これより大きいコピーは残さない）
const MAX_TEXT_BYTES: usize = 8 * 1024 * 1024;
/// 画像として残す上限（画素数。約 6000x5000 まで）
const MAX_IMAGE_PIXELS: u64 = 30_000_000;
const THUMB_MAX: u32 = 200;

pub enum Captured {
    Text(String),
    Image {
        png: Vec<u8>,
        thumb: Vec<u8>,
        width: u32,
        height: u32,
        hash: String,
    },
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hash_text(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(b"text\0");
    h.update(text.as_bytes());
    hex(&h.finalize())
}

pub fn hash_image(width: u32, height: u32, rgba: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(b"image\0");
    h.update(width.to_le_bytes());
    h.update(height.to_le_bytes());
    h.update(rgba);
    hex(&h.finalize())
}

/// RGBA の画素から、保存用の PNG と一覧用の小さな PNG を作る
pub fn encode_image(width: u32, height: u32, rgba: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let img = image::RgbaImage::from_raw(width, height, rgba.to_vec())?;
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img.clone())
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    let (tw, th) = fit(width, height, THUMB_MAX);
    let small = image::imageops::thumbnail(&img, tw, th);
    let mut thumb = Vec::new();
    image::DynamicImage::ImageRgba8(small)
        .write_to(&mut Cursor::new(&mut thumb), image::ImageFormat::Png)
        .ok()?;
    Some((png, thumb))
}

pub fn fit(w: u32, h: u32, max: u32) -> (u32, u32) {
    if w <= max && h <= max {
        return (w.max(1), h.max(1));
    }
    let scale = max as f64 / w.max(h) as f64;
    (
        ((w as f64 * scale).round() as u32).max(1),
        ((h as f64 * scale).round() as u32).max(1),
    )
}

fn open_clipboard() -> Option<Clipboard> {
    // ほかのアプリが一瞬つかんでいることがあるので、少し待って何回か試す
    for _ in 0..5 {
        if let Ok(c) = Clipboard::new() {
            return Some(c);
        }
        sleep(Duration::from_millis(40));
    }
    None
}

/// 今のクリップボードの中身を読む。文字を優先し、文字がなければ画像を読む。
pub fn read_clipboard(capture_images: bool) -> Option<Captured> {
    let mut cb = open_clipboard()?;
    if let Ok(text) = cb.get_text() {
        if !text.trim().is_empty() && text.len() <= MAX_TEXT_BYTES {
            return Some(Captured::Text(text));
        }
        if !text.is_empty() {
            return None;
        }
    }
    if !capture_images {
        return None;
    }
    let img = cb.get_image().ok()?;
    let (w, h) = (img.width as u32, img.height as u32);
    if w == 0 || h == 0 || (w as u64) * (h as u64) > MAX_IMAGE_PIXELS {
        return None;
    }
    let hash = hash_image(w, h, &img.bytes);
    let (png, thumb) = encode_image(w, h, &img.bytes)?;
    Some(Captured::Image {
        png,
        thumb,
        width: w,
        height: h,
        hash,
    })
}

pub fn write_text(text: &str) -> Result<(), String> {
    let mut cb = open_clipboard().ok_or("クリップボードを開けませんでした")?;
    cb.set_text(text.to_string()).map_err(|e| e.to_string())
}

pub fn write_png(png: &[u8]) -> Result<(), String> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let mut cb = open_clipboard().ok_or("クリップボードを開けませんでした")?;
    cb.set_image(ImageData {
        width: w as usize,
        height: h as usize,
        bytes: Cow::Owned(img.into_raw()),
    })
    .map_err(|e| e.to_string())
}

/// OCR に渡す前に大きさを整える（大きすぎれば縮め、小さすぎれば2倍にして読みやすくする）
pub fn prepare_for_ocr(png: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?;
    let (w, h) = (img.width(), img.height());
    let longest = w.max(h);
    let resized = if longest > 4000 {
        let (nw, nh) = fit(w, h, 4000);
        Some(img.resize(nw, nh, image::imageops::FilterType::Triangle))
    } else if longest < 600 {
        Some(img.resize(w * 2, h * 2, image::imageops::FilterType::CatmullRom))
    } else {
        None
    };
    match resized {
        None => Some(png.to_vec()),
        Some(r) => {
            let mut out = Vec::new();
            r.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
            Some(out)
        }
    }
}

/// OCR の単語を1行につなぐ。日本語どうしは空白なし、英数字どうしは空白を入れる。
pub fn join_words(words: &[String]) -> String {
    let mut out = String::new();
    for w in words {
        if let (Some(prev), Some(next)) = (out.chars().last(), w.chars().next()) {
            if prev.is_ascii_alphanumeric() && next.is_ascii_alphanumeric() {
                out.push(' ');
            } else if (prev.is_ascii_punctuation() && prev != '(' && prev != '[')
                && next.is_ascii_alphanumeric()
            {
                out.push(' ');
            }
        }
        out.push_str(w);
    }
    out
}
