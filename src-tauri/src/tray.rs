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
    let show = MenuItem::with_id(app, "show", "Show Pingy Fingers", true, None::<&str>)?;
    let check = MenuItem::with_id(app, "check", "Check now", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause monitoring", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Pingy Fingers", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show, &check, &separator, &pause, &quit])?;
    app.manage(TrayMenu {
        pause: pause.clone(),
    });

    let builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("Pingy Fingers — starting")
        .icon(tray_image("pending"))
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

    builder.build(app)?;
    if let Ok(snapshot) = crate::build_snapshot(app.handle()) {
        update(app.handle(), &snapshot);
    }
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

fn status_rgb(status: &str) -> (u8, u8, u8) {
    match status {
        "slow" => (211, 145, 32),
        "down" => (205, 72, 62),
        "paused" => (139, 150, 148),
        "pending" => (150, 160, 180),
        _ => (52, 168, 108),
    }
}

fn distance_to_segment(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let vx = b.0 - a.0;
    let vy = b.1 - a.1;
    let length_sq = vx * vx + vy * vy;
    let t = if length_sq <= f32::EPSILON {
        0.0
    } else {
        (((px - a.0) * vx + (py - a.1) * vy) / length_sq).clamp(0.0, 1.0)
    };
    let dx = px - (a.0 + t * vx);
    let dy = py - (a.1 + t * vy);
    (dx * dx + dy * dy).sqrt()
}

/// Draws the tray icon at runtime so every status is guaranteed its own colour,
/// instead of relying on bundled PNGs being reloaded correctly by the shell.
fn tray_image(status: &str) -> Image<'static> {
    const SIZE: u32 = 32;
    let (r, g, b) = status_rgb(status);
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let center = SIZE as f32 / 2.0;
    let radius = SIZE as f32 / 2.0 - 0.5;
    let scale = SIZE as f32 / 24.0;
    let pulse = [
        (4.5f32, 12.0f32),
        (9.0, 12.0),
        (11.5, 7.0),
        (14.5, 17.0),
        (17.0, 12.0),
        (19.5, 12.0),
    ]
    .map(|(x, y)| (x * scale, y * scale));

    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let d_center = ((px - center).powi(2) + (py - center).powi(2)).sqrt();
            let coverage = (radius - d_center + 0.5).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let mut d_line = f32::MAX;
            for pair in pulse.windows(2) {
                d_line = d_line.min(distance_to_segment(px, py, pair[0], pair[1]));
            }
            let (cr, cg, cb) = if d_line <= 1.7 { (255, 255, 255) } else { (r, g, b) };
            let index = ((y * SIZE + x) * 4) as usize;
            rgba[index] = cr;
            rgba[index + 1] = cg;
            rgba[index + 2] = cb;
            rgba[index + 3] = (coverage * 255.0).round() as u8;
        }
    }
    Image::new_owned(rgba, SIZE, SIZE)
}

pub fn update(app: &AppHandle, snapshot: &Snapshot) {
    let Some(tray) = app.tray_by_id("main-tray") else {
        return;
    };
    let overall = crate::visible_overall(snapshot);
    if tray.set_icon(Some(tray_image(overall))).is_err() {
        // Some Windows shells ignore the first modify request after creation.
        let _ = tray.set_visible(false);
        let _ = tray.set_icon(Some(tray_image(overall)));
        let _ = tray.set_visible(true);
    }
    let tooltip = if snapshot.paused {
        "Pingy Fingers — monitoring paused".to_string()
    } else if snapshot.summary.down > 0 {
        format!(
            "Pingy Fingers — {} target{} need attention",
            snapshot.summary.down,
            if snapshot.summary.down == 1 { "" } else { "s" }
        )
    } else if snapshot.summary.slow > 0 {
        format!(
            "Pingy Fingers — {} slow target{}",
            snapshot.summary.slow,
            if snapshot.summary.slow == 1 { "" } else { "s" }
        )
    } else if overall == "pending" {
        "Pingy Fingers — starting monitor".to_string()
    } else {
        "Pingy Fingers — all systems normal".to_string()
    };
    let _ = tray.set_tooltip(Some(tooltip));
    sync_pause_label(app, snapshot.paused);
}
