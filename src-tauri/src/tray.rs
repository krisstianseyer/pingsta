use crate::models::Snapshot;
use crate::{emit_snapshot, AppState};
use std::sync::atomic::Ordering;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub struct TrayMenu {
    pub pause: MenuItem<tauri::Wry>,
}

pub fn setup(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show Pingsta", true, None::<&str>)?;
    let check = MenuItem::with_id(app, "check", "Check now", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause monitoring", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Pingsta", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show, &check, &separator, &pause, &quit])?;
    app.manage(TrayMenu {
        pause: pause.clone(),
    });

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("Pingsta — starting")
        .icon(Image::from_bytes(include_bytes!("../icons/tray-idle.png"))?)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "check" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.force_check.store(true, Ordering::SeqCst);
                }
            }
            "pause" => toggle_pause(app),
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
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn sync_pause_label(app: &AppHandle, paused: bool) {
    if let Some(menu) = app.try_state::<TrayMenu>() {
        let label = if paused {
            "Resume monitoring"
        } else {
            "Pause monitoring"
        };
        let _ = menu.pause.set_text(label);
    }
}

fn toggle_pause(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        let paused = !state.paused.load(Ordering::SeqCst);
        state.paused.store(paused, Ordering::SeqCst);
        if !paused {
            state.force_check.store(true, Ordering::SeqCst);
        }
        sync_pause_label(app, paused);
        emit_snapshot(app);
    }
}

fn tray_image(status: &str) -> Image<'static> {
    let bytes: &'static [u8] = match status {
        "ok" => include_bytes!("../icons/tray-ok.png"),
        "slow" => include_bytes!("../icons/tray-slow.png"),
        "down" => include_bytes!("../icons/tray-down.png"),
        "paused" => include_bytes!("../icons/tray-paused.png"),
        _ => include_bytes!("../icons/tray-idle.png"),
    };
    Image::from_bytes(bytes).unwrap_or_else(|_| {
        Image::from_bytes(include_bytes!("../icons/tray-idle.png")).expect("bundled tray icon")
    })
}

pub fn update(app: &AppHandle, snapshot: &Snapshot) {
    let Some(tray) = app.tray_by_id("main-tray") else {
        return;
    };
    let overall = crate::visible_overall(snapshot);
    let tooltip = if snapshot.paused {
        "Pingsta — monitoring paused".to_string()
    } else if snapshot.summary.down > 0 {
        format!(
            "Pingsta — {} target{} need attention",
            snapshot.summary.down,
            if snapshot.summary.down == 1 { "" } else { "s" }
        )
    } else if snapshot.summary.slow > 0 {
        format!(
            "Pingsta — {} slow target{}",
            snapshot.summary.slow,
            if snapshot.summary.slow == 1 { "" } else { "s" }
        )
    } else if overall == "pending" {
        "Pingsta — starting monitor".to_string()
    } else {
        "Pingsta — all systems normal".to_string()
    };
    let _ = tray.set_icon(Some(tray_image(overall)));
    let _ = tray.set_tooltip(Some(tooltip));
    sync_pause_label(app, snapshot.paused);
}
