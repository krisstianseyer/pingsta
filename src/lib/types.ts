export type DotState = "ok" | "slow" | "down" | "pending" | "paused" | "disabled";
export type Deviation = "normal" | "spike" | "timeout" | "warming";

export interface Target {
  id: string;
  label: string;
  host: string;
  intervalSecs: number | null;
  timeoutMs: number | null;
  enabled: boolean;
}

export type ThemeMode = "system" | "light" | "dark";
export type UiScale = "compact" | "normal" | "large";
export type FocusStyle = "underline" | "border";

export interface Settings {
  globalIntervalSecs: number;
  distributeChecks: boolean;
  theme: ThemeMode;
  uiScale: UiScale;
  focusStyle: FocusStyle;
  greenMs: number;
  yellowMs: number;
  timeoutMs: number;
  medianWindow: number;
  medianWarmup: number;
  medianMultiplier: number;
  medianFloorMs: number;
  historyHours: number;
  notifications: boolean;
  notifyDown: boolean;
  notifyRecovery: boolean;
  notifySpike: boolean;
  notifySlow: boolean;
  notifySummary: boolean;
  suppressWhenFocused: boolean;
  minimizeToTray: boolean;
  startOnLogin: boolean;
  startHiddenAtLogin: boolean;
  autoUpdate: boolean;
  checkUpdatesOnLaunch: boolean;
  updateIntervalHours: number;
  showPingTotals: boolean;
}

export interface Sample {
  t: number;
  ms: number | null;
}

export interface PingTotals {
  sent: number;
  ok: number;
  failed: number;
  slow: number;
}

export interface TargetStatus {
  id: string;
  label: string;
  host: string;
  enabled: boolean;
  state: DotState;
  latestMs: number | null;
  medianMs: number | null;
  deviation: Deviation;
  checkedAt: number | null;
  resolvedIp: string | null;
  intervalSecs: number;
  samples: Sample[];
  message: string | null;
  sampleCount: number;
  nextCheckAt: number | null;
  totals: PingTotals;
}

export interface Summary {
  total: number;
  healthy: number;
  slow: number;
  down: number;
  disabled: number;
  paused: boolean;
  avgMs: number | null;
  worstLabel: string | null;
  worstMs: number | null;
  lastCheckedAt: number | null;
}

export interface AppInfo {
  version: string;
  os: string;
  repoUrl: string;
  tauri: boolean;
}

export interface Snapshot {
  targets: TargetStatus[];
  definitions: Target[];
  summary: Summary;
  settings: Settings;
  app: AppInfo;
  paused: boolean;
}

export type UpdateInfo = {
  version: string;
  notes: string | null;
  date: string | null;
};

export const DEFAULT_SETTINGS: Settings = {
  globalIntervalSecs: 30,
  distributeChecks: true,
  theme: "system",
  uiScale: "normal",
  focusStyle: "border",
  greenMs: 100,
  yellowMs: 300,
  timeoutMs: 3000,
  medianWindow: 250,
  medianWarmup: 10,
  medianMultiplier: 2,
  medianFloorMs: 75,
  historyHours: 24,
  notifications: true,
  notifyDown: true,
  notifyRecovery: true,
  notifySpike: true,
  notifySlow: true,
  notifySummary: true,
  suppressWhenFocused: true,
  minimizeToTray: false,
  startOnLogin: true,
  startHiddenAtLogin: true,
  autoUpdate: true,
  checkUpdatesOnLaunch: true,
  updateIntervalHours: 24,
  showPingTotals: true,
};

export const DEFAULT_HOSTS: Array<Pick<Target, "label" | "host">> = [
  { label: "Google DNS", host: "8.8.8.8" },
  { label: "Cloudflare DNS", host: "1.1.1.1" },
  { label: "Quad9 DNS", host: "9.9.9.9" },
  { label: "Google", host: "www.google.com" },
  { label: "Cloudflare", host: "cloudflare.com" },
  { label: "Loopback", host: "127.0.0.1" },
  { label: "Localhost", host: "localhost" },
  { label: "LAN gateway", host: "192.168.1.1" },
];

export const INTERVAL_OPTIONS = [5, 10, 15, 30, 60, 120, 300] as const;

export const LIMITS = {
  greenMs: [10, 5000],
  yellowMs: [20, 10000],
  timeoutMs: [500, 15000],
  medianWindow: [10, 250],
  medianWarmup: [3, 50],
  medianFloorMs: [0, 2000],
  historyHours: [1, 168],
  updateIntervalHours: [1, 168],
  targets: 100,
} as const;
