//! The Tauri shell: windows, menu bar, hotkey and the commands the pages call.

use crate::dictation::{Msg, Status, Worker};
use crate::history::{Entry, History};
use crate::settings::{RIGHT_OPTION, Settings};
use crate::{audio, macos, models};
use objc2_app_kit::NSPasteboard;
use serde::Serialize;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const ICON_SIZE: (f64, f64) = (72.0, 72.0);
const LABEL_SIZE: (f64, f64) = (460.0, 72.0);
/** How often old history is cleared while the app sits idle. */
const EXPIRE_EVERY: Duration = Duration::from_secs(60 * 60);

struct Shared {
    dir: PathBuf,
    settings: Arc<Mutex<Settings>>,
    history: Arc<Mutex<History>>,
    tx: Sender<Msg>,
    /** Model files being downloaded now. */
    downloading: Mutex<HashSet<String>>,
}

impl Shared {
    fn model_dir(&self) -> PathBuf {
        self.dir.join("models")
    }
}

#[derive(Serialize)]
struct View {
    settings: Settings,
    packs: Vec<models::Pack>,
    microphones: Vec<String>,
    accessibility: bool,
    microphone_denied: bool,
}

#[tauri::command]
fn view(s: State<Shared>) -> View {
    View {
        settings: s.settings.lock().unwrap().clone(),
        packs: models::packs(&s.model_dir()),
        microphones: audio::devices(),
        accessibility: macos::trusted(false),
        microphone_denied: macos::mic_denied(),
    }
}

/** Makes the hotkey setting active. @param app the app @param hotkey RIGHT_OPTION or a shortcut */
fn register_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    shortcuts.unregister_all().map_err(|e| e.to_string())?;
    if hotkey == RIGHT_OPTION {
        return Ok(());
    }
    shortcuts
        .on_shortcut(hotkey, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                let _ = app.state::<Shared>().tx.send(Msg::Toggle);
            }
        })
        .map_err(|e| format!("cannot use {hotkey}: {e}"))
}

/** Saves new settings and applies them. @param app the app @param new the settings */
fn apply(app: &AppHandle, mut new: Settings) -> Result<(), String> {
    let s = app.state::<Shared>();
    let old = s.settings.lock().unwrap().clone();
    if models::ready(&s.model_dir(), &new.language).is_none() {
        return Err("download that language first".into());
    }
    new.icon_position = old.icon_position;
    if new.hotkey != old.hotkey {
        register_hotkey(app, &new.hotkey).inspect_err(|_| {
            let _ = register_hotkey(app, &old.hotkey);
        })?;
    }
    new.save(&s.dir).map_err(|e| e.to_string())?;
    let reload = new.language != old.language;
    *s.settings.lock().unwrap() = new;
    if reload {
        let _ = s.tx.send(Msg::Preload);
    }
    refresh_menu(app);
    let _ = app.emit_to("main", "changed", ());
    Ok(())
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    apply(&app, settings)
}

#[tauri::command]
async fn download_model(app: AppHandle, lang: String, file: String) -> Result<(), String> {
    let s = app.state::<Shared>();
    let dir = s.model_dir();
    if !s.downloading.lock().unwrap().insert(file.clone()) {
        return Ok(());
    }
    let (handle, name) = (app.clone(), file.clone());
    let result = tauri::async_runtime::spawn_blocking(move || {
        models::download(&dir, &lang, |percent| {
            let _ = handle.emit_to("main", "progress", (&name, percent));
        })
    })
    .await
    .map_err(|e| e.to_string());
    s.downloading.lock().unwrap().remove(&file);
    refresh_menu(&app);
    result?
}

#[tauri::command]
fn delete_model(app: AppHandle, file: String) -> Result<(), String> {
    let s = app.state::<Shared>();
    models::delete(&s.model_dir(), &file)?;
    let settings = s.settings.lock().unwrap().clone();
    if models::ready(&s.model_dir(), &settings.language).is_none() {
        apply(&app, Settings { language: "en".into(), ..settings })?;
    }
    refresh_menu(&app);
    Ok(())
}

#[tauri::command]
fn history_list(s: State<Shared>, query: String) -> Result<Vec<Entry>, String> {
    s.history.lock().unwrap().list(&query).map_err(|e| e.to_string())
}

#[tauri::command]
fn history_delete(s: State<Shared>, id: i64) -> Result<(), String> {
    s.history.lock().unwrap().delete(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn history_clear(s: State<Shared>) -> Result<(), String> {
    s.history.lock().unwrap().clear().map_err(|e| e.to_string())
}

#[tauri::command]
fn copy_text(text: String) {
    macos::write_clipboard(&NSPasteboard::generalPasteboard(), &text);
}

#[tauri::command]
fn toggle(s: State<Shared>) {
    let _ = s.tx.send(Msg::Toggle);
}

/** Shows the menu bar menu at the cursor. Its clicks reach the tray's menu handler. */
#[tauri::command]
fn show_menu(app: AppHandle, window: tauri::WebviewWindow) -> Result<(), String> {
    let menu = menu(&app).map_err(|e| e.to_string())?;
    window.popup_menu(&menu).map_err(|e| e.to_string())
}

/** Widens the overlay while the label shows. */
#[tauri::command]
fn set_expanded(app: AppHandle, expanded: bool) {
    if let Some(w) = app.get_webview_window("overlay") {
        let (width, height) = if expanded { LABEL_SIZE } else { ICON_SIZE };
        let _ = w.set_size(LogicalSize::new(width, height));
    }
}

#[tauri::command]
fn open_accessibility_settings() {
    macos::trusted(true);
    let _ = std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .spawn();
}

/** @param app the app @param tab history or settings */
fn show_main(app: &AppHandle, tab: &str) {
    let window = match app.get_webview_window("main") {
        Some(w) => {
            let _ = w.emit("tab", tab);
            w
        }
        None => {
            let url = WebviewUrl::App(format!("main.html#{tab}").into());
            let Ok(w) = WebviewWindowBuilder::new(app, "main", url).title("TinyDictate").inner_size(720.0, 620.0).build()
            else {
                return;
            };
            w
        }
    };
    let _ = window.show();
    let _ = app.show();
    let _ = window.set_focus();
}

/** @param app the app @return the menu bar menu, listing downloaded languages */
fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let s = app.state::<Shared>();
    let current = s.settings.lock().unwrap().language.clone();
    let languages = Submenu::with_id(app, "languages", "Language", true)?;
    for pack in models::packs(&s.model_dir()).iter().filter(|p| p.installed) {
        for (code, name) in &pack.languages {
            let id = format!("lang:{code}");
            languages.append(&CheckMenuItem::with_id(app, id, name, true, *code == current, None::<&str>)?)?;
        }
    }
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "toggle", "Start or stop dictation", true, None::<&str>)?,
            &languages,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "history", "History", true, None::<&str>)?,
            &MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Quit TinyDictate", true, None::<&str>)?,
        ],
    )
}

fn refresh_menu(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("tray"), menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "toggle" => drop(app.state::<Shared>().tx.send(Msg::Toggle)),
        "history" | "settings" => show_main(app, id),
        "quit" => app.exit(0),
        _ => {
            if let Some(code) = id.strip_prefix("lang:") {
                let current = app.state::<Shared>().settings.lock().unwrap().clone();
                let _ = apply(app, Settings { language: code.into(), ..current });
            }
        }
    }
}

/** Creates the floating icon. @param app the app @param at saved position in pixels */
fn overlay(app: &AppHandle, at: Option<(i32, i32)>) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("TinyDictate")
        .inner_size(ICON_SIZE.0, ICON_SIZE.1)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .accept_first_mouse(true)
        .build()?;
    unsafe { macos::make_floating_panel(window.ns_window()?) };
    let monitors = window.available_monitors()?;
    let visible = at.filter(|(x, y)| {
        monitors.iter().any(|m| {
            let (p, s) = (m.position(), m.size());
            (p.x..p.x + s.width as i32).contains(x) && (p.y..p.y + s.height as i32).contains(y)
        })
    });
    match (visible, window.primary_monitor()?) {
        (Some((x, y)), _) => window.set_position(PhysicalPosition::new(x, y))?,
        (None, Some(m)) => {
            let (p, s) = (m.position(), m.size());
            window.set_position(PhysicalPosition::new(p.x + s.width as i32 / 3, p.y + s.height as i32 * 4 / 5))?
        }
        _ => {}
    }
    let handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Moved(p) = event {
            let s = handle.state::<Shared>();
            s.settings.lock().unwrap().icon_position = Some((p.x, p.y));
        }
    });
    Ok(())
}

/** Waits for Accessibility, without which other apps' keys cannot be seen, then watches right Option and Esc. */
fn watch_keys(app: AppHandle) {
    std::thread::spawn(move || {
        while !macos::trusted(false) {
            std::thread::sleep(Duration::from_secs(1));
        }
        let (tap, escape) = (app.clone(), app.clone());
        let _ = app.run_on_main_thread(move || {
            macos::watch_keys(
                move || {
                    let s = tap.state::<Shared>();
                    if s.settings.lock().unwrap().hotkey == RIGHT_OPTION {
                        let _ = s.tx.send(Msg::Toggle);
                    }
                },
                // The worker ignores it unless a dictation is running.
                move || drop(escape.state::<Shared>().tx.send(Msg::Cancel)),
            );
        });
    });
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    let handle = app.handle().clone();
    let dir = handle.path().app_data_dir()?;
    models::install_builtin(&dir.join("models"))?;
    let mut loaded = Settings::load(&dir);
    if models::ready(&dir.join("models"), &loaded.language).is_none() {
        loaded.language = "en".into();
    }
    let settings = Arc::new(Mutex::new(loaded.clone()));
    let history = Arc::new(Mutex::new(History::open(&dir.join("history.db"))?));
    let idle = history.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(EXPIRE_EVERY);
            idle.lock().unwrap().expire();
        }
    });
    let (tx, rx) = std::sync::mpsc::channel();
    app.manage(Shared {
        dir: dir.clone(),
        settings: settings.clone(),
        history: history.clone(),
        tx: tx.clone(),
        downloading: Mutex::default(),
    });

    let status = handle.clone();
    let worker = Worker {
        dir,
        settings,
        history,
        tx: tx.clone(),
        status: Box::new(move |s: Status| {
            if matches!(s.state, "pasted" | "copied" | "discarded" | "done" | "unknown" | "error") {
                let _ = status.emit_to("main", "changed", ());
            }
            let _ = status.emit_to("overlay", "status", s);
        }),
    };
    std::thread::Builder::new().name("dictation".into()).spawn(move || worker.run(rx))?;
    let _ = tx.send(Msg::Preload);

    TrayIconBuilder::with_id("tray")
        .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .icon_as_template(true)
        .menu(&menu(&handle)?)
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
        .build(app)?;
    overlay(&handle, loaded.icon_position)?;
    if let Err(e) = register_hotkey(&handle, &loaded.hotkey) {
        eprintln!("{e}");
    }
    if !macos::trusted(false) {
        macos::trusted(true);
    }
    watch_keys(handle);
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            view,
            save_settings,
            download_model,
            delete_model,
            history_list,
            history_delete,
            history_clear,
            copy_text,
            toggle,
            show_menu,
            set_expanded,
            open_accessibility_settings
        ])
        .setup(setup)
        .build(tauri::generate_context!())
        .expect("could not start")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // The icon position changes often, so it is saved once on the way out.
                let s = app.state::<Shared>();
                let _ = s.settings.lock().unwrap().save(&s.dir);
            }
        });
}
