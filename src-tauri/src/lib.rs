pub mod clip;
pub mod engine;
pub mod db;
pub mod platform;
pub mod selftest;
pub mod settings;

use crate::engine::{Core, PastePart};
use crate::db::{ItemSummary, Snippet};
use crate::settings::Settings;
use serde::Serialize;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, RunEvent, State, WindowEvent, Wry};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const MAIN: &str = "main";
const EVT_CHANGED: &str = "clipshelf://changed";
const EVT_SHOWN: &str = "clipshelf://shown";

static LAST_SHOWN_MS: AtomicI64 = AtomicI64::new(0);

struct TrayPause(Mutex<Option<CheckMenuItem<Wry>>>);

type Res<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

// ---- ウィンドウ ----

fn center_on_cursor_monitor(app: &AppHandle, w: &tauri::WebviewWindow) {
    let Ok(cursor) = app.cursor_position() else { return };
    let Ok(Some(mon)) = app.monitor_from_point(cursor.x, cursor.y) else { return };
    let Ok(size) = w.outer_size() else { return };
    let mp = mon.position();
    let ms = mon.size();
    let x = mp.x + (ms.width as i32 - size.width as i32) / 2;
    let y = mp.y + (ms.height as i32 - size.height as i32) / 3;
    let _ = w.set_position(PhysicalPosition::new(x.max(mp.x), y.max(mp.y)));
}

fn show_main(app: &AppHandle, tab: &str) {
    let Some(w) = app.get_webview_window(MAIN) else { return };
    platform::remember_foreground();
    center_on_cursor_monitor(app, &w);
    LAST_SHOWN_MS.store(engine::now_ms(), Ordering::SeqCst);
    let _ = w.show();
    let _ = w.unminimize();
    let _ = w.set_focus();
    let _ = app.emit(EVT_SHOWN, tab.to_string());
}

fn hide_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.hide();
    }
    // Mac ではアプリごと隠すと、前のアプリに自動で戻る
    #[cfg(target_os = "macos")]
    {
        let _ = app.hide();
    }
}

fn toggle_main(app: &AppHandle) {
    let Some(w) = app.get_webview_window(MAIN) else { return };
    if w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false) {
        hide_main(app);
    } else {
        show_main(app, "history");
    }
}

fn apply_hotkey(app: &AppHandle, hotkey: &str) -> Res<()> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    gs.register(hotkey)
        .map_err(|e| format!("ショートカット「{hotkey}」を使えませんでした（{e}）"))
}

fn set_paused(app: &AppHandle, core: &Core, paused: bool) {
    core.paused.store(paused, Ordering::SeqCst);
    if let Some(item) = app.state::<TrayPause>().0.lock().unwrap().as_ref() {
        let _ = item.set_checked(paused);
    }
    if let Some(tray) = app.tray_by_id("main") {
        let tip = if paused {
            "クリップシェルフ（記録を一時停止中）"
        } else {
            "クリップシェルフ"
        };
        let _ = tray.set_tooltip(Some(tip));
    }
    core.emit("status");
}

// ---- 画面から呼ぶ命令 ----

#[tauri::command]
fn list_items(core: State<Arc<Core>>, query: String, filter: String, limit: i64, offset: i64) -> Res<Vec<ItemSummary>> {
    core.db.lock().unwrap().list(&query, &filter, limit.clamp(1, 500), offset.max(0)).map_err(err)
}

#[tauri::command]
fn get_full_text(core: State<Arc<Core>>, id: i64) -> Res<Option<String>> {
    core.db.lock().unwrap().get_text(id).map_err(err)
}

#[tauri::command]
fn get_image(core: State<Arc<Core>>, id: i64) -> Res<Option<String>> {
    core.db.lock().unwrap().get_image_data_url(id).map_err(err)
}

#[tauri::command]
fn paste_items(app: AppHandle, core: State<Arc<Core>>, ids: Vec<i64>) -> Res<()> {
    let parts = core.prepare_paste(&ids)?;
    paste_parts(app, core.inner().clone(), parts);
    Ok(())
}

fn paste_parts(app: AppHandle, core: Arc<Core>, parts: Vec<PastePart>) {
    hide_main(&app);
    std::thread::spawn(move || {
        for part in &parts {
            if core.write_part(part).is_err() {
                break;
            }
            platform::paste_to_previous();
            // 貼り付け先が読み終わるまで待ってから次を書く
            std::thread::sleep(Duration::from_millis(if parts.len() > 1 { 300 } else { 50 }));
        }
        core.emit("history");
    });
}

#[tauri::command]
fn copy_items(app: AppHandle, core: State<Arc<Core>>, ids: Vec<i64>) -> Res<()> {
    let parts = core.prepare_paste(&ids)?;
    if let Some(first) = parts.first() {
        core.write_part(first)?;
    }
    hide_main(&app);
    core.emit("history");
    Ok(())
}

#[tauri::command]
fn set_pinned(core: State<Arc<Core>>, id: i64, pinned: bool) -> Res<()> {
    core.db.lock().unwrap().set_pinned(id, pinned).map_err(err)?;
    core.emit("history");
    Ok(())
}

#[tauri::command]
fn delete_item(core: State<Arc<Core>>, id: i64) -> Res<()> {
    core.db.lock().unwrap().delete(id).map_err(err)?;
    core.emit("history");
    Ok(())
}

#[tauri::command]
fn clear_history(core: State<Arc<Core>>) -> Res<usize> {
    let n = core.db.lock().unwrap().clear_unpinned().map_err(err)?;
    core.emit("history");
    Ok(n)
}

#[tauri::command]
fn list_snippets(core: State<Arc<Core>>, query: String) -> Res<Vec<Snippet>> {
    core.db.lock().unwrap().list_snippets(&query).map_err(err)
}

#[tauri::command]
fn save_snippet(core: State<Arc<Core>>, id: Option<i64>, title: String, body: String) -> Res<i64> {
    let title = if title.trim().is_empty() {
        body.lines().next().unwrap_or("").chars().take(40).collect()
    } else {
        title.trim().to_string()
    };
    if body.is_empty() {
        return Err("本文が空です".into());
    }
    core.db
        .lock()
        .unwrap()
        .save_snippet(id, &title, &body, engine::now_ms())
        .map_err(err)
}

#[tauri::command]
fn delete_snippet(core: State<Arc<Core>>, id: i64) -> Res<()> {
    core.db.lock().unwrap().delete_snippet(id).map_err(err)
}

#[tauri::command]
fn paste_snippet(app: AppHandle, core: State<Arc<Core>>, id: i64) -> Res<()> {
    let s = core
        .db
        .lock()
        .unwrap()
        .get_snippet(id)
        .map_err(err)?
        .ok_or("見つかりません")?;
    paste_parts(app, core.inner().clone(), vec![PastePart::Text(s.body)]);
    Ok(())
}

#[tauri::command]
fn get_settings(core: State<Arc<Core>>) -> Settings {
    core.settings()
}

#[tauri::command]
fn save_settings(app: AppHandle, core: State<Arc<Core>>, settings: Settings) -> Res<Settings> {
    let old = core.settings();
    if settings.hotkey != old.hotkey {
        if let Err(e) = apply_hotkey(&app, &settings.hotkey) {
            let _ = apply_hotkey(&app, &old.hotkey);
            return Err(e);
        }
    }
    let saved = core.save_settings(settings)?;
    let al = app.autolaunch();
    if saved.autostart {
        let _ = al.enable();
    } else if al.is_enabled().unwrap_or(false) {
        let _ = al.disable();
    }
    core.emit("history");
    Ok(saved)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    paused: bool,
    ocr_pending: usize,
    ocr_supported: bool,
    count: i64,
    version: String,
    platform: String,
    data_dir: String,
}

#[tauri::command]
fn get_status(app: AppHandle, core: State<Arc<Core>>) -> Status {
    Status {
        paused: core.paused.load(Ordering::SeqCst),
        ocr_pending: core.ocr_pending.load(Ordering::SeqCst),
        ocr_supported: platform::ocr_supported(),
        count: core.db.lock().unwrap().count().unwrap_or(0),
        version: app.package_info().version.to_string(),
        platform: platform::PLATFORM.into(),
        data_dir: core.data_dir.to_string_lossy().to_string(),
    }
}

#[tauri::command]
fn set_paused_cmd(app: AppHandle, core: State<Arc<Core>>, paused: bool) {
    set_paused(&app, &core, paused);
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    hide_main(&app);
}

// ---- 起動 ----

fn build_tray(app: &AppHandle, core: Arc<Core>) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "履歴を開く", true, None::<&str>)?;
    let snippets = MenuItem::with_id(app, "snippets", "よく使う文", true, None::<&str>)?;
    let pause = CheckMenuItem::with_id(app, "pause", "記録を一時停止", true, false, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "設定", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "終了", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &snippets, &pause, &settings, &sep, &quit])?;
    *app.state::<TrayPause>().0.lock().unwrap() = Some(pause.clone());

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("クリップシェルフ")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "open" => show_main(app, "history"),
            "snippets" => show_main(app, "snippets"),
            "settings" => show_main(app, "settings"),
            "pause" => {
                let now = !core.paused.load(Ordering::SeqCst);
                set_paused(app, &core, now);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle(), "history");
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app, "history");
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_main(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .manage(TrayPause(Mutex::new(None)))
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let data_dir = app.path().app_data_dir()?;
            let core = Core::open(&data_dir)?;
            let handle = app.handle().clone();
            core.set_notify(Arc::new(move |what: &str| {
                let _ = handle.emit(EVT_CHANGED, what.to_string());
            }));
            app.manage(core.clone());

            let s = core.settings();
            if let Err(e) = apply_hotkey(app.handle(), &s.hotkey) {
                // 既定のキーでやり直す
                eprintln!("{e}");
                let _ = apply_hotkey(app.handle(), settings::default_hotkey());
            }
            build_tray(app.handle(), core.clone())?;
            core.start_ocr_worker();
            engine::start_monitor(core.clone());

            if let Some(w) = app.get_webview_window(MAIN) {
                let h = app.handle().clone();
                w.on_window_event(move |e| match e {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        hide_main(&h);
                    }
                    WindowEvent::Focused(false) => {
                        // 出した直後のちらつきでは閉じない
                        if engine::now_ms() - LAST_SHOWN_MS.load(Ordering::SeqCst) > 400 {
                            if let Some(w) = h.get_webview_window(MAIN) {
                                let _ = w.hide();
                            }
                        }
                    }
                    _ => {}
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_items,
            get_full_text,
            get_image,
            paste_items,
            copy_items,
            set_pinned,
            delete_item,
            clear_history,
            list_snippets,
            save_snippet,
            delete_snippet,
            paste_snippet,
            get_settings,
            save_settings,
            get_status,
            set_paused_cmd,
            hide_window,
        ])
        .build(tauri::generate_context!())
        .expect("クリップシェルフを起動できませんでした");

    app.run(|_app, event| {
        // ウィンドウを閉じても終わらず、トレイに残る（「終了」を選んだときだけ終わる）
        if let RunEvent::ExitRequested { api, code, .. } = event {
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}
