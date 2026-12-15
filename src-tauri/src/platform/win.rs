//! Windows 用

use crate::clip::join_words;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::thread::sleep;
use std::time::Duration;

use windows::core::{w, PWSTR};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, GetClipboardOwner, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
};

pub const PLATFORM: &str = "windows";

static PREV_WINDOW: AtomicIsize = AtomicIsize::new(0);

fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    pid
}

fn process_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let file = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string();
        Some(file.strip_suffix(".exe").or(file.strip_suffix(".EXE")).unwrap_or(&file).to_string())
    }
}

pub fn remember_foreground() {
    unsafe {
        let h = GetForegroundWindow();
        if h.0.is_null() || pid_of(h) == GetCurrentProcessId() {
            return;
        }
        PREV_WINDOW.store(h.0 as isize, Ordering::SeqCst);
    }
}

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn modifiers_down() -> bool {
    unsafe {
        [VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_CONTROL]
            .iter()
            .any(|vk| (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0)
    }
}

pub fn paste_to_previous() {
    let prev = HWND(PREV_WINDOW.load(Ordering::SeqCst) as *mut c_void);
    unsafe {
        if !prev.0.is_null() && IsWindow(Some(prev)).as_bool() {
            let _ = SetForegroundWindow(prev);
        }
    }
    // 押したままのキー（Shift など）が離れるまで少し待つ（最大 1 秒）
    for _ in 0..20 {
        if !modifiers_down() {
            break;
        }
        sleep(Duration::from_millis(50));
    }
    sleep(Duration::from_millis(60));
    let inputs = [
        key(VK_CONTROL, false),
        key(VK_V, false),
        key(VK_V, true),
        key(VK_CONTROL, true),
    ];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn format_available(fmt: u32) -> bool {
    fmt != 0 && unsafe { IsClipboardFormatAvailable(fmt).is_ok() }
}

/// クリップボードの DWORD 値を読む（CanIncludeInClipboardHistory など）
fn read_dword_format(fmt: u32) -> Option<u32> {
    unsafe {
        let mut opened = false;
        for _ in 0..5 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            sleep(Duration::from_millis(20));
        }
        if !opened {
            return None;
        }
        let mut value = None;
        if let Ok(h) = GetClipboardData(fmt) {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u8;
            if !p.is_null() {
                if GlobalSize(g) >= 4 {
                    value = Some(std::ptr::read_unaligned(p as *const u32));
                }
                let _ = GlobalUnlock(g);
            }
        }
        let _ = CloseClipboard();
        value
    }
}

/// パスワード管理アプリなどが付ける「記録しないで」の印を確かめる
/// （KeePass・1Password・Bitwarden などが使う Windows の決まり）
pub fn clipboard_is_concealed() -> bool {
    unsafe {
        let exclude = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if format_available(exclude) {
            return true;
        }
        let viewer_ignore = RegisterClipboardFormatW(w!("Clipboard Viewer Ignore"));
        if format_available(viewer_ignore) {
            return true;
        }
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if format_available(history) {
            if let Some(0) = read_dword_format(history) {
                return true;
            }
        }
    }
    false
}

fn clipboard_owner_pid() -> u32 {
    unsafe {
        match GetClipboardOwner() {
            Ok(h) if !h.0.is_null() => pid_of(h),
            _ => 0,
        }
    }
}

pub fn clipboard_source_app() -> Option<String> {
    let pid = clipboard_owner_pid();
    let pid = if pid != 0 {
        pid
    } else {
        unsafe { pid_of(GetForegroundWindow()) }
    };
    process_name(pid)
}

pub fn is_own_clipboard() -> bool {
    let pid = clipboard_owner_pid();
    pid != 0 && pid == unsafe { GetCurrentProcessId() }
}

pub fn ocr_supported() -> bool {
    OcrEngine::TryCreateFromUserProfileLanguages().is_ok()
}

/// Windows 標準の文字認識（Windows.Media.Ocr）で画像の文字を読む
pub fn ocr_png(png: &[u8]) -> Result<String, String> {
    ocr_inner(png).map_err(|e| e.message().to_string())
}

fn ocr_inner(png: &[u8]) -> windows::core::Result<String> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(png)?;
    writer.StoreAsync()?.join()?;
    writer.FlushAsync()?.join()?;
    writer.DetachStream()?;
    stream.Seek(0)?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let bitmap = decoder.GetSoftwareBitmapAsync()?.join()?;
    let bitmap =
        SoftwareBitmap::ConvertWithAlpha(&bitmap, BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let result = engine.RecognizeAsync(&bitmap)?.join()?;
    let mut lines = Vec::new();
    for line in result.Lines()? {
        let mut words = Vec::new();
        for word in line.Words()? {
            words.push(word.Text()?.to_string_lossy());
        }
        let joined = join_words(&words);
        if !joined.trim().is_empty() {
            lines.push(joined);
        }
    }
    Ok(lines.join("\n"))
}
