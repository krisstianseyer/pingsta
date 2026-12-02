use serde::{Deserialize, Serialize};

pub const STATUS_EVENT: &str = "pingy-fingers://status";
pub const REPO_URL: &str = "https://github.com/krisstianseyer/pingy-fingers";
pub const DEFAULT_TARGET_LIMIT: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub global_interval_secs: u64,
    pub distribute_checks: bool,
    pub theme: String,
    pub ui_scale: String,
    pub focus_style: String,
    pub green_ms: u64,
    pub yellow_ms: u64,
    pub timeout_ms: u64,
    pub median_window: u32,
    pub median_warmup: u32,
    pub median_multiplier: f64,
    pub median_floor_ms: f64,
    pub history_hours: u32,
    pub notifications: bool,
    pub notify_down: bool,
    pub notify_recovery: bool,
    pub notify_spike: bool,
    pub notify_slow: bool,
    pub notify_summary: bool,
    pub suppress_when_focused: bool,
    pub minimize_to_tray: bool,
    pub start_on_login: bool,
    pub start_hidden_at_login: bool,
    pub auto_update: bool,
    pub check_updates_on_launch: bool,
    pub update_interval_hours: u32,
    pub show_ping_totals: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            global_interval_secs: 30,
            distribute_checks: true,
            theme: "system".into(),
            ui_scale: "normal".into(),
            focus_style: "border".into(),
            green_ms: 100,
            yellow_ms: 300,
            timeout_ms: 3000,
            median_window: 250,
            median_warmup: 10,
            median_multiplier: 2.0,
            median_floor_ms: 75.0,
            history_hours: 24,
            notifications: true,
            notify_down: true,
            notify_recovery: true,
            notify_spike: true,
            notify_slow: true,
            notify_summary: true,
            suppress_when_focused: true,
            minimize_to_tray: false,
            start_on_login: true,
            start_hidden_at_login: true,
            auto_update: true,
            check_updates_on_launch: true,
            update_interval_hours: 24,
            show_ping_totals: true,
        }
    }
}

fn clamp_u64(value: u64, min: u64, max: u64) -> u64 {
    value.clamp(min, max)
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        self.global_interval_secs = clamp_u64(self.global_interval_secs, 5, 3600);
        self.green_ms = clamp_u64(self.green_ms, 10, 5000);
        self.yellow_ms = clamp_u64(self.yellow_ms, self.green_ms + 10, 10000);
        self.timeout_ms = clamp_u64(self.timeout_ms, 500, 15000);
        self.median_window = self.median_window.clamp(10, 250);
        self.median_warmup = self.median_warmup.clamp(3, self.median_window);
        if !self.median_multiplier.is_finite() {
            self.median_multiplier = 2.0;
        }
        self.median_multiplier = (self.median_multiplier.clamp(1.2, 10.0) * 10.0).round() / 10.0;
        self.median_floor_ms = self.median_floor_ms.clamp(0.0, 2000.0);
        self.history_hours = self.history_hours.clamp(1, 168);
        self.update_interval_hours = self.update_interval_hours.clamp(1, 168);
        if !matches!(self.theme.as_str(), "light" | "dark" | "system") {
            self.theme = "system".into();
        }
        if !matches!(self.ui_scale.as_str(), "compact" | "normal" | "large") {
            self.ui_scale = "normal".into();
        }
        if !matches!(self.focus_style.as_str(), "underline" | "border") {
            self.focus_style = "border".into();
        }
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub id: String,
    pub label: String,
    pub host: String,
    #[serde(default)]
    pub interval_secs: Option<u64>,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_enabled() -> bool {
    true
}

impl Target {
    pub fn interval(&self, settings: &Settings) -> u64 {
        self.interval_secs
            .unwrap_or(settings.global_interval_secs)
            .clamp(5, 3600)
    }

    pub fn timeout(&self, settings: &Settings) -> u64 {
        self.timeout_ms
            .unwrap_or(settings.timeout_ms)
            .clamp(200, 15000)
    }

    pub fn sanitized(mut self) -> Result<Self, String> {
        self.host = self.host.trim().to_string();
        self.label = self.label.trim().to_string();
        if self.id.trim().is_empty() {
            self.id = uuid::Uuid::new_v4().to_string();
        }
        if self.id.len() > 64
            || !self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("Target id is invalid.".into());
        }
        if self.host.is_empty() {
            return Err("A hostname or IP address is required.".into());
        }
        if self.host.len() > 253 {
            return Err("Hostname is too long.".into());
        }
        if self.host.starts_with('-') {
            return Err("Hostname cannot start with a dash.".into());
        }
        if self.host.chars().any(char::is_whitespace) {
            return Err("Hostname cannot contain spaces.".into());
        }
        if !self
            .host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '[' | ']'))
        {
            return Err("Hostname contains unsupported characters.".into());
        }
        if self.label.chars().count() > 60 {
            return Err("Label must be 60 characters or fewer.".into());
        }
        if self.label.is_empty() {
            self.label = self.host.clone();
        }
        if let Some(interval) = self.interval_secs {
            if !(5..=3600).contains(&interval) {
                return Err("Interval must be between 5 and 3600 seconds.".into());
            }
        }
        if let Some(timeout) = self.timeout_ms {
            if !(200..=15000).contains(&timeout) {
                return Err("Timeout must be between 200 and 15000 ms.".into());
            }
        }
        Ok(self)
    }
}

pub fn default_targets(gateway: &str) -> Vec<Target> {
    let seeds = [
        ("Google DNS", "8.8.8.8"),
        ("Cloudflare DNS", "1.1.1.1"),
        ("Quad9 DNS", "9.9.9.9"),
        ("Google", "www.google.com"),
        ("Cloudflare", "cloudflare.com"),
        ("Loopback", "127.0.0.1"),
        ("Localhost", "localhost"),
        ("LAN gateway", gateway),
    ];
    seeds
        .iter()
        .map(|(label, host)| Target {
            id: uuid::Uuid::new_v4().to_string(),
            label: (*label).to_string(),
            host: (*host).to_string(),
            interval_secs: None,
            timeout_ms: None,
            enabled: true,
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub t: i64,
    pub ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PingTotals {
    pub sent: u32,
    pub ok: u32,
    pub failed: u32,
    pub slow: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetStatus {
    pub id: String,
    pub label: String,
    pub host: String,
    pub enabled: bool,
    pub state: String,
    pub latest_ms: Option<f64>,
    pub median_ms: Option<f64>,
    pub deviation: String,
    pub checked_at: Option<i64>,
    pub resolved_ip: Option<String>,
    pub interval_secs: u64,
    pub samples: Vec<Sample>,
    pub message: Option<String>,
    pub sample_count: u32,
    pub next_check_at: Option<i64>,
    pub totals: PingTotals,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total: usize,
    pub healthy: usize,
    pub slow: usize,
    pub down: usize,
    pub disabled: usize,
    pub paused: bool,
    pub avg_ms: Option<f64>,
    pub worst_label: Option<String>,
    pub worst_ms: Option<f64>,
    pub last_checked_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub os: String,
    pub repo_url: String,
    pub tauri: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub targets: Vec<TargetStatus>,
    pub definitions: Vec<Target>,
    pub summary: Summary,
    pub settings: Settings,
    pub app: AppInfo,
    pub paused: bool,
}

pub fn app_info() -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        repo_url: REPO_URL.to_string(),
        tauri: true,
    }
}
