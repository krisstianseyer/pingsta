mod models;
mod probe;
mod scheduler;
mod store;
mod tray;

use chrono::Utc;
use models::{
    app_info, default_targets, Sample, Settings, Snapshot, Summary, Target, TargetStatus,
    STATUS_EVENT,
};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use store::Store;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartExt};

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub targets: Mutex<Vec<Target>>,
    pub store: Store,
    pub paused: AtomicBool,
    pub focused: AtomicBool,
    pub force_check: AtomicBool,
    pub last_checks: Mutex<HashMap<String, Instant>>,
    pub in_flight: Mutex<HashSet<String>>,
    pub prev_states: Mutex<HashMap<String, String>>,
    pub prev_summary: Mutex<String>,
    pub scheduler_origin: Instant,
    pub config_dir: PathBuf,
}

fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 0 {
        Some((sorted[mid - 1] + sorted[mid]) / 2.0)
    } else {
        Some(sorted[mid])
    }
}

fn next_check_at(
    state: &AppState,
    settings: &Settings,
    targets: &[Target],
    target: &Target,
) -> Option<i64> {
    if !target.enabled {
        return None;
    }
    let now_ms = state.scheduler_origin.elapsed().as_secs_f64() * 1000.0;
    let last_ms = state
        .last_checks
        .lock()
        .ok()
        .and_then(|checks| checks.get(&target.id).copied())
        .map(|instant| {
            instant.duration_since(state.scheduler_origin).as_secs_f64() * 1000.0
        });

    let delay_ms = if settings.distribute_checks && target.interval_secs.is_none() {
        let globals: Vec<&Target> = targets
            .iter()
            .filter(|entry| entry.enabled && entry.interval_secs.is_none())
            .collect();
        let count = globals.len() as f64;
        if count == 0.0 {
            0.0
        } else if let Some(index) = globals.iter().position(|entry| entry.id == target.id) {
            let period_ms = settings.global_interval_secs as f64 * 1000.0;
            let offset_ms = index as f64 * (period_ms / count);
            let cycle = (now_ms / period_ms).floor();
            let slot_ms = (cycle * period_ms + offset_ms).max(0.0);
            if slot_ms > now_ms {
                slot_ms - now_ms
            } else if last_ms.map(|last| last < slot_ms).unwrap_or(true) {
                0.0
            } else {
                (slot_ms + period_ms - now_ms).max(0.0)
            }
        } else {
            0.0
        }
    } else {
        let interval_ms = target.interval(settings) as f64 * 1000.0;
        match last_ms {
            Some(last) => (last + interval_ms - now_ms).max(0.0),
            None => 0.0,
        }
    };

    Some(Utc::now().timestamp_millis() + delay_ms.round() as i64)
}

pub fn status_for(
    state: &AppState,
    settings: &Settings,
    targets: &[Target],
    target: &Target,
) -> TargetStatus {
    let samples: Vec<Sample> = state.store.samples(&target.id, 60);
    let successes = state.store.successes(&target.id, settings.median_window);
    let resolved_ip = state.store.last_resolved_ip(&target.id);
    let last_message = state.store.last_message(&target.id);
    let totals = state.store.totals(&target.id, settings.green_ms);
    let last = samples.last();
    let latest = last.and_then(|sample| sample.ms);
    let checked_at = last.map(|sample| sample.t);
    let sample_count = successes.len() as u32;

    let median_ms = if sample_count >= settings.median_warmup {
        median(&successes)
    } else {
        None
    };

    let (state_name, message) = if !target.enabled {
        ("disabled", None)
    } else if last.is_none() {
        ("pending", None)
    } else if latest.is_none() {
        ("down", Some(last_message.unwrap_or_else(|| "Timed out".into())))
    } else if latest.unwrap_or_default() > settings.yellow_ms as f64 {
        ("down", Some("Very slow response".into()))
    } else if latest.unwrap_or_default() > settings.green_ms as f64 {
        ("slow", None)
    } else {
        ("ok", None)
    };

    let deviation = if !target.enabled {
        "normal"
    } else if last.is_some() && latest.is_none() {
        "timeout"
    } else if median_ms.is_none() {
        "warming"
    } else {
        let med = median_ms.unwrap_or_default();
        let current = latest.unwrap_or_default();
        if current > med * settings.median_multiplier && current - med > settings.median_floor_ms {
            "spike"
        } else {
            "normal"
        }
    };

    TargetStatus {
        id: target.id.clone(),
        label: target.label.clone(),
        host: target.host.clone(),
        enabled: target.enabled,
        state: state_name.to_string(),
        latest_ms: latest,
        median_ms,
        deviation: deviation.to_string(),
        checked_at,
        resolved_ip,
        interval_secs: target.interval(settings),
        samples,
        message,
        sample_count,
        next_check_at: next_check_at(state, settings, targets, target),
        totals,
    }
}

fn summarize(statuses: &[TargetStatus], paused: bool) -> Summary {
    let enabled: Vec<&TargetStatus> = statuses.iter().filter(|status| status.enabled).collect();
    let healthy = enabled.iter().filter(|status| status.state == "ok").count();
    let slow = enabled.iter().filter(|status| status.state == "slow").count();
    let down = enabled.iter().filter(|status| status.state == "down").count();
    let values: Vec<f64> = enabled
        .iter()
        .filter_map(|status| status.latest_ms)
        .collect();
    let avg_ms = if values.is_empty() {
        None
    } else {
        Some(values.iter().sum::<f64>() / values.len() as f64)
    };
    let worst = enabled
        .iter()
        .filter(|status| status.latest_ms.is_some())
        .max_by(|a, b| {
            a.latest_ms
                .unwrap_or_default()
                .partial_cmp(&b.latest_ms.unwrap_or_default())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    let last_checked_at = enabled
        .iter()
        .filter_map(|status| status.checked_at)
        .max();
    Summary {
        total: statuses.len(),
        healthy,
        slow,
        down,
        disabled: statuses.iter().filter(|status| !status.enabled).count(),
        paused,
        avg_ms,
        worst_label: worst.map(|status| status.label.clone()),
        worst_ms: worst.and_then(|status| status.latest_ms),
        last_checked_at,
    }
}

pub fn build_snapshot(app: &AppHandle) -> Result<Snapshot, String> {
    let state = app.state::<AppState>();
    let settings = state
        .settings
        .lock()
        .map_err(|_| "Settings lock is poisoned".to_string())?
        .clone();
    let targets = state
        .targets
        .lock()
        .map_err(|_| "Targets lock is poisoned".to_string())?
        .clone();
    let paused = state.paused.load(Ordering::SeqCst);
    let statuses: Vec<TargetStatus> = targets
        .iter()
        .map(|target| status_for(&state, &settings, &targets, target))
        .collect();
    let summary = summarize(&statuses, paused);
    Ok(Snapshot {
        targets: statuses,
        definitions: targets,
        summary,
        settings,
        app: app_info(),
        paused,
    })
}

pub fn emit_snapshot(app: &AppHandle) {
    if let Ok(snapshot) = build_snapshot(app) {
        let _ = app.emit(STATUS_EVENT, &snapshot);
        tray::update(app, &snapshot);
    }
}

fn read_settings(dir: &Path) -> Settings {
    fs_read_json::<Settings>(&dir.join("settings.json"))
        .unwrap_or_default()
        .sanitized()
}

fn read_targets(dir: &Path) -> Option<Vec<Target>> {
    fs_read_json::<Vec<Target>>(&dir.join("targets.json")).map(|targets| {
        targets
            .into_iter()
            .filter_map(|target| target.sanitized().ok())
            .collect()
    })
}

fn fs_read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<T>(&raw).ok()
}

fn write_json<T: Serialize>(dir: &Path, name: &str, value: &T) -> Result<(), String> {
    let path = dir.join(name);
    let temp = dir.join(format!(".{name}.tmp"));
    let bytes = serde_json::to_vec_pretty(value).map_err(|err| err.to_string())?;
    std::fs::write(&temp, bytes).map_err(|err| format!("Could not write {name}: {err}"))?;
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    std::fs::rename(&temp, &path).map_err(|err| format!("Could not save {name}: {err}"))
}

fn sync_autostart(app: &AppHandle, settings: &Settings) {
    let manager = app.autolaunch();
    let enabled = manager.is_enabled().unwrap_or(false);
    if settings.start_on_login && !enabled {
        let _ = manager.enable();
    } else if !settings.start_on_login && enabled {
        let _ = manager.disable();
    }
}

fn setup_state(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;

    let settings = read_settings(&dir);
    let targets = match read_targets(&dir) {
        Some(targets) => targets,
        None => {
            let gateway = probe::default_gateway();
            let defaults = default_targets(&gateway);
            let _ = write_json(&dir, "targets.json", &defaults);
            defaults
        }
    };

    let store = Store::open(&dir.join("history.db"))?;
    let state = AppState {
        settings: Mutex::new(settings.clone()),
        targets: Mutex::new(targets),
        store,
        paused: AtomicBool::new(false),
        focused: AtomicBool::new(false),
        force_check: AtomicBool::new(!settings.distribute_checks),
        last_checks: Mutex::new(HashMap::new()),
        in_flight: Mutex::new(HashSet::new()),
        prev_states: Mutex::new(HashMap::new()),
        prev_summary: Mutex::new(String::new()),
        scheduler_origin: Instant::now(),
        config_dir: dir,
    };
    app.manage(state);
    sync_autostart(app, &settings);
    Ok(())
}

fn visible_overall(snapshot: &Snapshot) -> &'static str {
    if snapshot.paused {
        return "paused";
    }
    if snapshot.summary.down > 0 {
        return "down";
    }
    if snapshot.summary.slow > 0 {
        return "slow";
    }
    if snapshot
        .targets
        .iter()
        .any(|target| target.enabled && target.state == "pending")
    {
        return "pending";
    }
    "ok"
}

#[tauri::command]
fn get_snapshot(app: AppHandle) -> Result<Snapshot, String> {
    build_snapshot(&app)
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    let settings = settings.sanitized();
    {
        let state = app.state::<AppState>();
        write_json(&state.config_dir, "settings.json", &settings)?;
        *state
            .settings
            .lock()
            .map_err(|_| "Settings lock is poisoned".to_string())? = settings.clone();
        let cutoff = Utc::now().timestamp_millis() - settings.history_hours as i64 * 3_600_000;
        state.store.trim(cutoff);
    }
    sync_autostart(&app, &settings);
    emit_snapshot(&app);
    Ok(settings)
}

#[tauri::command]
fn save_targets(app: AppHandle, targets: Vec<Target>) -> Result<Vec<Target>, String> {
    if targets.len() > models::DEFAULT_TARGET_LIMIT {
        return Err("Pingy Fingers supports up to 100 targets.".into());
    }
    let mut sanitized = Vec::with_capacity(targets.len());
    let mut ids = HashSet::new();
    let mut hosts = HashSet::new();
    for target in targets {
        let target = target.sanitized()?;
        if !ids.insert(target.id.clone()) {
            return Err("Target ids must be unique.".into());
        }
        if !hosts.insert(target.host.to_lowercase()) {
            return Err("Each target needs a unique hostname or IP.".into());
        }
        sanitized.push(target);
    }

    {
        let state = app.state::<AppState>();
        let old_ids: Vec<String> = state
            .targets
            .lock()
            .map_err(|_| "Targets lock is poisoned".to_string())?
            .iter()
            .map(|target| target.id.clone())
            .collect();
        let new_ids: HashSet<&str> = sanitized.iter().map(|target| target.id.as_str()).collect();
        let removed: Vec<String> = old_ids
            .into_iter()
            .filter(|id| !new_ids.contains(id.as_str()))
            .collect();

        write_json(&state.config_dir, "targets.json", &sanitized)?;
        *state
            .targets
            .lock()
            .map_err(|_| "Targets lock is poisoned".to_string())? = sanitized.clone();
        state.store.remove_targets(&removed);
        state
            .last_checks
            .lock()
            .map_err(|_| "Scheduler lock is poisoned".to_string())?
            .clear();
        for id in &removed {
            state
                .prev_states
                .lock()
                .map_err(|_| "Notification lock is poisoned".to_string())?
                .remove(id);
        }
        state.force_check.store(true, Ordering::SeqCst);
    }
    emit_snapshot(&app);
    Ok(sanitized)
}

#[tauri::command]
fn ping_now(app: AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.force_check.store(true, Ordering::SeqCst);
    }
}

#[tauri::command]
fn set_paused(app: AppHandle, paused: bool) {
    let state = app.state::<AppState>();
    state.paused.store(paused, Ordering::SeqCst);
    if !paused {
        state.force_check.store(true, Ordering::SeqCst);
    }
    tray::sync_pause_label(&app, paused);
    emit_snapshot(&app);
}

#[tauri::command]
fn set_window_focused(app: AppHandle, focused: bool) {
    if let Some(state) = app.try_state::<AppState>() {
        state.focused.store(focused, Ordering::SeqCst);
    }
}

#[tauri::command]
fn clear_history(app: AppHandle) {
    let state = app.state::<AppState>();
    state.store.clear();
    state.force_check.store(true, Ordering::SeqCst);
    emit_snapshot(&app);
}

#[tauri::command]
fn should_start_hidden(app: AppHandle) -> bool {
    let state = app.state::<AppState>();
    let settings = state.settings.lock().map(|value| value.clone()).unwrap_or_default();
    let hidden_flag = std::env::args().any(|arg| arg == "--hidden" || arg == "--autostart");
    hidden_flag && settings.start_hidden_at_login
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            save_settings,
            save_targets,
            ping_now,
            set_paused,
            set_window_focused,
            clear_history,
            should_start_hidden
        ])
        .setup(|app| {
            setup_state(app.handle())?;
            tray::setup(app)?;
            if let Some(window) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { .. } = event {
                        handle.exit(0);
                    }
                });
            }
            scheduler::start(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Pingy Fingers");
}
