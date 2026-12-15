//! Windows・Mac 以外（ビルドを通すためだけの最小限）

pub const PLATFORM: &str = "other";

pub fn remember_foreground() {}
pub fn paste_to_previous() {}
pub fn clipboard_is_concealed() -> bool {
    false
}
pub fn clipboard_source_app() -> Option<String> {
    None
}
pub fn is_own_clipboard() -> bool {
    false
}
pub fn ocr_supported() -> bool {
    false
}
pub fn ocr_png(_png: &[u8]) -> Result<String, String> {
    Err("このOSでは使えません".into())
}
