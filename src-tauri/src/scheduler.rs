use crate::models::{Settings, Snapshot, Target, TargetStatus};
use crate::{build_snapshot, probe, AppState};
use chrono::Utc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

struct FlightGuard {
    app: AppHandle,
    id: String,
}

impl Drop for FlightGuard {
    fn drop(&mut self) {
        if let Some(state) = self.app.try_state::<AppState>() {
            if let Ok(mut in_flight) = state.in_flight.lock() {
                in_flight.remove(&self.id);
            }
            if let Ok(mut last_checks) = state.last_checks.lock() {
                last_checks.insert(self.id.clone(), Instant::now());
            }
        }
    }
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tick(&app).await;
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    });
}

async fn tick(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let force = state.force_check.swap(false, Ordering::SeqCst);
    let paused = state.paused.load(Ordering::SeqCst);
    if paused && !force {
        return;
    }

    let settings = match state.settings.lock() {
        Ok(value) => value.clone(),
        Err(_) => return,
    };
    let targets = match state.targets.lock() {
        Ok(value) => value.clone(),
        Err(_) => return,
    };

    let now = Instant::now();
    let origin = state.scheduler_origin;
    let distribute = settings.distribute_checks;
    let period_ms = settings.global_interval_secs as f64 * 1_000.0;
    let global_ids: Vec<String> = targets
        .iter()
        .filter(|target| target.enabled && target.interval_secs.is_none())
        .map(|target| target.id.clone())
        .collect();
    let spacing_ms = if global_ids.is_empty() {
        0.0
    } else {
        period_ms / global_ids.len() as f64
    };
    let elapsed_ms = now.duration_since(origin).as_secs_f64() * 1_000.0;

    let mut due: Vec<Target> = Vec::new();
    {
        let Ok(mut in_flight) = state.in_flight.lock() else {
            return;
        };
        let Ok(last_checks) = state.last_checks.lock() else {
            return;
        };
        for target in targets.iter().filter(|target| target.enabled) {
            if in_flight.contains(&target.id) {
                continue;
            }
            let is_due = if force {
                true
            } else if distribute && target.interval_secs.is_none() && !global_ids.is_empty() {
                // Each global-interval entry owns a slot inside the interval window.
                let index = global_ids
                    .iter()
                    .position(|id| id == &target.id)
                    .unwrap_or(0);
                let cycle = (elapsed_ms / period_ms).floor();
                let slot_ms = cycle * period_ms + index as f64 * spacing_ms;
                if slot_ms > elapsed_ms {
                    false
                } else {
                    let slot = origin + Duration::from_secs_f64(slot_ms / 1_000.0);
                    last_checks
                        .get(&target.id)
                        .map(|last| *last < slot)
                        .unwrap_or(true)
                }
            } else {
                let interval = Duration::from_secs(target.interval(&settings));
                last_checks
                    .get(&target.id)
                    .map(|last| now.duration_since(*last) >= interval)
                    .unwrap_or(true)
            };
            if is_due {
                in_flight.insert(target.id.clone());
                due.push(target.clone());
            }
        }
    }

    for target in due {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            check_target(handle, target).await;
        });
    }
}

async fn check_target(app: AppHandle, target: Target) {
    let guard = FlightGuard {
        app: app.clone(),
        id: target.id.clone(),
    };

    let settings = match app.try_state::<AppState>().and_then(|state| {
        state.settings.lock().ok().map(|value| value.clone())
    }) {
        Some(settings) => settings,
        None => return,
    };
    let timeout = target.timeout(&settings);
    let host = target.host.clone();
    let outcome = match tauri::async_runtime::spawn_blocking(move || probe::ping_host(&host, timeout)).await {
        Ok(result) => result,
        Err(_) => probe::ProbeResult {
            ms: None,
            resolved_ip: None,
            message: Some("Probe task failed".to_string()),
        },
    };

    let checked_at = Utc::now().timestamp_millis();
    {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        let exists = state
            .targets
            .lock()
            .map(|targets| targets.iter().any(|entry| entry.id == target.id))
            .unwrap_or(false);
        if !exists {
            return;
        }
        state
            .store
            .insert(&target.id, checked_at, outcome.ms, outcome.resolved_ip.as_deref(), outcome.message.as_deref());
        let cutoff = checked_at - settings.history_hours as i64 * 3_600_000;
        state.store.trim(cutoff);
    }

    drop(guard);

    let snapshot = match build_snapshot(&app) {
        Ok(snapshot) => snapshot,
        Err(_) => return,
    };
    let Some(status) = snapshot.targets.iter().find(|entry| entry.id == target.id) else {
        return;
    };

    record_transition(&app, &snapshot, status, &settings);

    let _ = app.emit(crate::models::STATUS_EVENT, &snapshot);
    crate::tray::update(&app, &snapshot);
}

fn record_transition(app: &AppHandle, snapshot: &Snapshot, status: &TargetStatus, settings: &Settings) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let current_key = format!("{}|{}", status.state, status.deviation);
    let previous = {
        let Ok(mut states) = state.prev_states.lock() else {
            return;
        };
        let previous = states.get(&status.id).cloned();
        states.insert(status.id.clone(), current_key);
        previous
    };

    let focused = state.focused.load(Ordering::SeqCst);
    let allowed = settings.notifications && !(settings.suppress_when_focused && focused);

    let mut notice: Option<(String, String)> = None;
    if let Some(previous) = previous {
        let (prev_state, prev_deviation) = previous
            .split_once('|')
            .unwrap_or((previous.as_str(), "normal"));
        if allowed {
            if status.state == "down" && prev_state != "down" && settings.notify_down {
                let body = if let Some(ms) = status.latest_ms {
                    format!(
                        "{} responded in {}, above the {} ms limit.",
                        status.label,
                        format_ms(Some(ms)),
                        settings.yellow_ms
                    )
                } else {
                    format!(
                        "{} ({}) did not respond within {} s.",
                        status.label,
                        status.host,
                        (target_timeout(settings, snapshot, &status.id) as f64 / 1000.0).round()
                    )
                };
                notice = Some(("Pingy Fingers — target down".into(), body));
            } else if prev_state == "down" && status.state != "down" && settings.notify_recovery {
                let body = format!(
                    "{} is responding again ({}).",
                    status.label,
                    format_ms(status.latest_ms)
                );
                notice = Some(("Pingy Fingers — target recovered".into(), body));
            } else if status.state == "slow" && prev_state != "slow" && settings.notify_slow {
                let body = format!(
                    "{} is slow: {} (green under {} ms).",
                    status.label,
                    format_ms(status.latest_ms),
                    settings.green_ms
                );
                notice = Some(("Pingy Fingers — slow response".into(), body));
            } else if status.deviation == "spike"
                && prev_deviation != "spike"
                && settings.notify_spike
                && status.state != "down"
            {
                let body = format!(
                    "{} spiked to {}; its median is {}.",
                    status.label,
                    format_ms(status.latest_ms),
                    format_ms(status.median_ms)
                );
                notice = Some(("Pingy Fingers — latency spike".into(), body));
            }
        }
    }

    if let Some((title, body)) = &notice {
        send(app, title, body);
    }

    let key = format!(
        "{}:{}:{}",
        snapshot.summary.down, snapshot.summary.slow, snapshot.summary.total
    );
    let summary_changed = {
        let Ok(mut previous) = state.prev_summary.lock() else {
            return;
        };
        let changed = !previous.is_empty() && *previous != key;
        *previous = key;
        changed
    };
    if summary_changed && allowed && settings.notify_summary && notice.is_none() {
        let body = format!(
            "{} down · {} slow · {} healthy of {} targets.",
            snapshot.summary.down,
            snapshot.summary.slow,
            snapshot.summary.healthy,
            snapshot.summary.total.saturating_sub(snapshot.summary.disabled)
        );
        send(app, "Pingy Fingers — status changed", &body);
    }
}

fn target_timeout(settings: &Settings, snapshot: &Snapshot, id: &str) -> u64 {
    snapshot
        .definitions
        .iter()
        .find(|target| target.id == id)
        .map(|target| target.timeout(settings))
        .unwrap_or(settings.timeout_ms)
}

fn format_ms(value: Option<f64>) -> String {
    match value {
        Some(ms) if ms < 10.0 => format!("{ms:.1} ms"),
        Some(ms) => format!("{:.0} ms", ms.round()),
        None => "no reply".into(),
    }
}

fn send(app: &AppHandle, title: &str, body: &str) {
    let _ = app
        .notification()
        .builder()
        .title(title)
        .body(body)
        .show();
}
