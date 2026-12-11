#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const PICKER_LABEL: &str = "picker";
const OVERLAY_LABEL: &str = "overlay";
const MAX_RECENT: usize = 8;

/// Set just before a real quit so the exit request is not swallowed by the
/// "keep running in the tray" rule.
static EXITING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize, Deserialize)]
struct Tint {
    hex: String,
    alpha: f64,
}

#[derive(Clone, Serialize, Deserialize)]
struct Swatch {
    name: String,
    hex: String,
    #[serde(default)]
    group: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Settings {
    tint: Tint,
    enabled: bool,
    recent: Vec<String>,
    #[serde(default = "default_palette")]
    palette: Vec<Swatch>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tint: Tint {
                hex: "#FBF3C0".into(),
                alpha: 0.28,
            },
            // Start untinted: the first launch shows the picker, and nothing
            // covers the screen until the user chooses a colour.
            enabled: false,
            recent: Vec::new(),
            palette: default_palette(),
        }
    }
}

fn swatch(name: &str, hex: &str, group: &str) -> Swatch {
    Swatch {
        name: name.into(),
        hex: hex.into(),
        group: Some(group.into()),
    }
}

/// Shipped palette. Reset restores exactly this list.
fn default_palette() -> Vec<Swatch> {
    const IRLEN: &str = "Irlen overlays";
    const MORE: &str = "More tints";
    vec![
        swatch("Aqua", "#BFEDE4", IRLEN),
        swatch("Blue-Grey", "#C7D2E3", IRLEN),
        swatch("Goldenrod", "#EFD48F", IRLEN),
        swatch("Grey", "#DEDEDE", IRLEN),
        swatch("Green", "#C2E5A8", IRLEN),
        swatch("Peach", "#FBD3B4", IRLEN),
        swatch("Purple", "#C6AEE4", IRLEN),
        swatch("Rose", "#F6C2CD", IRLEN),
        swatch("Turquoise", "#ABE7DB", IRLEN),
        swatch("Yellow", "#F8E88F", IRLEN),
        swatch("Pale Blue", "#D6E6FA", MORE),
        swatch("Sky Blue", "#BFDDF7", MORE),
        swatch("Pale Green", "#DCEFD4", MORE),
        swatch("Mint Green", "#D2F2DC", MORE),
        swatch("Sea Green", "#C6E8CE", MORE),
        swatch("Golden Yellow", "#F3DE8E", MORE),
        swatch("Pale Yellow", "#FBF3C0", MORE),
        swatch("Cream", "#FFF8E7", MORE),
        swatch("Ivory", "#FBF6EA", MORE),
        swatch("Beige", "#EFE4CC", MORE),
        swatch("Apricot", "#FBDCC0", MORE),
        swatch("Orange", "#FBD0A8", MORE),
        swatch("Coral", "#F9C6B6", MORE),
        swatch("Pale Pink", "#FBDCE4", MORE),
        swatch("Rose Pink", "#F7C6D3", MORE),
        swatch("Lavender", "#E4DCF8", MORE),
        swatch("Lilac", "#D8CDEF", MORE),
        swatch("Light Grey", "#F2F2F2", MORE),
    ]
}

struct AppState {
    settings: Mutex<Settings>,
}

fn settings_path(app: &AppHandle) -> std::path::PathBuf {
    let dir = app
        .path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    dir.join("settings.json")
}

fn load(app: &AppHandle) -> Settings {
    std::fs::read_to_string(settings_path(app))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save(app: &AppHandle, settings: &Settings) {
    let path = settings_path(app);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(path, json);
    }
}

fn broadcast(app: &AppHandle, settings: &Settings) {
    let _ = app.emit_to(OVERLAY_LABEL, "tint", settings.clone());
}

// ---------------------------------------------------------------- commands

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn apply_tint(app: AppHandle, hex: String, alpha: f64, state: State<AppState>) -> Settings {
    let snapshot = {
        let mut settings = state.settings.lock().unwrap();
        settings.tint = Tint {
            hex: hex.clone(),
            alpha: alpha.clamp(0.0, 0.85),
        };
        settings.enabled = true;
        if settings.recent.first() != Some(&hex) {
            settings.recent.retain(|c| c != &hex);
            settings.recent.insert(0, hex);
            settings.recent.truncate(MAX_RECENT);
        }
        settings.clone()
    };
    save(&app, &snapshot);
    broadcast(&app, &snapshot);
    snapshot
}

#[tauri::command]
fn set_enabled(app: AppHandle, enabled: bool, state: State<AppState>) -> Settings {
    let snapshot = {
        let mut settings = state.settings.lock().unwrap();
        settings.enabled = enabled;
        settings.clone()
    };
    save(&app, &snapshot);
    broadcast(&app, &snapshot);
    snapshot
}

/// Normalise `#RGB` / `#RRGGBB` (with or without the hash) to `#RRGGBB`.
fn normalize_hex(raw: &str) -> Option<String> {
    let value = raw.trim().trim_start_matches('#');
    let expanded = if value.len() == 3 {
        value.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        value.to_string()
    };
    if expanded.len() != 6 || !expanded.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", expanded.to_ascii_uppercase()))
}

fn sanitize(palette: Vec<Swatch>) -> Vec<Swatch> {
    palette
        .into_iter()
        .filter_map(|item| {
            let hex = normalize_hex(&item.hex)?;
            let name = match item.name.trim() {
                "" => hex.clone(),
                other => other.to_string(),
            };
            Some(Swatch {
                name,
                hex,
                group: item.group,
            })
        })
        .take(60)
        .collect()
}

#[tauri::command]
fn set_palette(app: AppHandle, palette: Vec<Swatch>, state: State<AppState>) -> Settings {
    let snapshot = {
        let mut settings = state.settings.lock().unwrap();
        settings.palette = sanitize(palette);
        settings.clone()
    };
    save(&app, &snapshot);
    snapshot
}

#[tauri::command]
fn reset_palette(app: AppHandle, state: State<AppState>) -> Settings {
    let snapshot = {
        let mut settings = state.settings.lock().unwrap();
        settings.palette = default_palette();
        settings.clone()
    };
    save(&app, &snapshot);
    snapshot
}

// ---------------------------------------------------------------- windows

fn show_picker(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(PICKER_LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.center();
        // The overlay is built after the picker and is always-on-top, so it
        // paints over it. Re-asserting topmost moves the picker to the front
        // of the topmost band.
        let _ = window.set_always_on_top(false);
        let _ = window.set_always_on_top(true);
        let _ = window.set_focus();
    }
}

#[tauri::command]
fn hide_picker(app: AppHandle) {
    if let Some(window) = app.get_webview_window(PICKER_LABEL) {
        let _ = window.hide();
    }
}

fn toggle_overlay(app: &AppHandle) {
    let snapshot = {
        let state = app.state::<AppState>();
        let mut settings = state.settings.lock().unwrap();
        settings.enabled = !settings.enabled;
        settings.clone()
    };
    save(app, &snapshot);
    broadcast(app, &snapshot);
}

/// Full-screen, transparent, always-on-top, click-through tint window.
///
/// Only the primary monitor for now. For multi-monitor support build one
/// window per `available_monitors()` entry using the `overlay-<n>` labels.
fn spawn_overlay(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window(OVERLAY_LABEL).is_some() {
        return Ok(());
    }

    let window = WebviewWindowBuilder::new(
        app,
        OVERLAY_LABEL,
        WebviewUrl::App("overlay.html".into()),
    )
    .title("ColorEase overlay")
    .transparent(true)
    .decorations(false)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .focused(false)
    .visible(false)
    .build()?;

    if let Some(monitor) = app.primary_monitor()? {
        let scale = monitor.scale_factor();
        let position = monitor.position();
        let size = monitor.size();
        // Monitor geometry is physical; window setters take logical units.
        let _ = window.set_position(tauri::LogicalPosition::new(
            position.x as f64 / scale,
            position.y as f64 / scale,
        ));
        let _ = window.set_size(tauri::LogicalSize::new(
            size.width as f64 / scale,
            size.height as f64 / scale,
        ));
    }

    window.set_ignore_cursor_events(true)?;
    window.show()?;
    Ok(())
}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let pick = MenuItem::with_id(app, "pick", "Pick a tint…", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Toggle overlay", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&pick, &toggle, &quit])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("ColorEase")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "pick" => show_picker(app),
            "toggle" => toggle_overlay(app),
            "quit" => {
                EXITING.store(true, Ordering::SeqCst);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_picker(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

// ---------------------------------------------------------------- main

fn main() {
    let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyC);

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(move |app| {
            let handle = app.handle().clone();

            let settings = load(&handle);
            app.manage(AppState {
                settings: Mutex::new(settings.clone()),
            });

            save(&handle, &settings);
            setup_tray(&handle)?;
            spawn_overlay(&handle)?;
            broadcast(&handle, &settings);

            // Closing the picker must hide it, not destroy it: the hotkey and
            // the tray both look the window up by label.
            if let Some(picker) = handle.get_webview_window(PICKER_LABEL) {
                let window = picker.clone();
                picker.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                });
            }

            // Ship a visible UI on launch instead of starting silently in the tray.
            show_picker(&handle);

            handle.global_shortcut().on_shortcut(shortcut, |app, _shortcut, event| {
                if event.state() == ShortcutState::Pressed {
                    show_picker(app);
                }
            })?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            apply_tint,
            set_enabled,
            set_palette,
            reset_palette,
            hide_picker
        ])
        .build(tauri::generate_context!())
        .expect("failed to build ColorEase")
        .run(|_app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                if !EXITING.load(Ordering::SeqCst) {
                    api.prevent_exit();
                }
            }
        });
}
