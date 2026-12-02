import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  DEFAULT_HOSTS,
  DEFAULT_SETTINGS,
  type AppInfo,
  type Sample,
  type Settings,
  type Snapshot,
  type Summary,
  type Target,
  type TargetStatus,
  type UpdateInfo,
} from "./types";

export const isTauri = "__TAURI_INTERNALS__" in window;

export const REPO_URL = "https://github.com/krisstianseyer/pingy-fingers";
export const RELEASES_URL = `${REPO_URL}/releases/latest`;

const STATUS_EVENT = "pingy-fingers://status";
const SETTINGS_KEY = "pingy-fingers:settings";
const TARGETS_KEY = "pingy-fingers:targets";

export async function getSnapshot(): Promise<Snapshot> {
  if (isTauri) return invoke<Snapshot>("get_snapshot");
  return mockSnapshot();
}

export async function saveSettings(settings: Settings): Promise<Settings> {
  if (isTauri) return invoke<Settings>("save_settings", { settings });
  localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  mock.settings = settings;
  return settings;
}

export async function saveTargets(targets: Target[]): Promise<Target[]> {
  if (isTauri) return invoke<Target[]>("save_targets", { targets });
  localStorage.setItem(TARGETS_KEY, JSON.stringify(targets));
  mock.targets = targets;
  for (const target of targets) {
    if (!mock.samples[target.id]) mock.samples[target.id] = seedSamples(baseFor(target.host), 80);
  }
  return targets;
}

export async function pingNow(): Promise<void> {
  if (isTauri) return invoke("ping_now");
  mock.tick(true);
}

export async function setPaused(paused: boolean): Promise<void> {
  if (isTauri) return invoke("set_paused", { paused });
  mock.paused = paused;
  mock.emit();
}

export async function setWindowFocused(focused: boolean): Promise<void> {
  if (!isTauri) return;
  await invoke("set_window_focused", { focused });
}

export async function clearHistory(): Promise<void> {
  if (isTauri) return invoke("clear_history");
  mock.samples = {};
  for (const target of mock.targets) {
    mock.samples[target.id] = seedSamples(baseFor(target.host), 12);
  }
  mock.emit();
}

export async function shouldStartHidden(): Promise<boolean> {
  if (!isTauri) return false;
  return invoke<boolean>("should_start_hidden");
}

export async function listenSnapshot(handler: (snapshot: Snapshot) => void): Promise<UnlistenFn> {
  if (isTauri) {
    return listen<Snapshot>(STATUS_EVENT, (event) => handler(event.payload));
  }
  mock.listeners.add(handler);
  return () => {
    mock.listeners.delete(handler);
  };
}

export async function openRepo(): Promise<void> {
  await openUrl(REPO_URL);
}

export async function openReleases(): Promise<void> {
  await openUrl(RELEASES_URL);
}

export async function checkForUpdate(os = "unknown"): Promise<UpdateInfo | null> {
  if (!isTauri) return null;
  if (os === "linux") return checkLinuxRelease();
  const update = await check();
  if (!update) return null;
  pendingUpdate = update;
  return {
    version: update.version,
    notes: update.body ?? null,
    date: update.date ?? null,
  };
}

function compareVersions(a: string, b: string): number {
  const left = a.split(".").map((part) => Number(part.replace(/\D.*$/, "")) || 0);
  const right = b.split(".").map((part) => Number(part.replace(/\D.*$/, "")) || 0);
  for (let index = 0; index < Math.max(left.length, right.length); index += 1) {
    const diff = (left[index] ?? 0) - (right[index] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

async function checkLinuxRelease(): Promise<UpdateInfo | null> {
  try {
    const response = await fetch(`https://api.github.com/repos/krisstianseyer/pingy-fingers/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!response.ok) return null;
    const body = (await response.json()) as {
      tag_name?: string;
      body?: string | null;
      published_at?: string | null;
    };
    const version = (body.tag_name ?? "").replace(/^v/, "");
    if (!version || compareVersions(version, __APP_VERSION__) <= 0) return null;
    return {
      version,
      notes: body.body ?? null,
      date: body.published_at ?? null,
    };
  } catch {
    return null;
  }
}

let pendingUpdate: Update | null = null;

export type UpdateProgress =
  | { kind: "started"; total: number | null }
  | { kind: "progress"; downloaded: number; total: number | null }
  | { kind: "finished" };

export async function installUpdate(onProgress?: (progress: UpdateProgress) => void): Promise<void> {
  if (!isTauri) return;
  const update = pendingUpdate ?? (await check());
  if (!update) throw new Error("No update is available.");
  let total: number | null = null;
  let downloaded = 0;
  await update.downloadAndInstall((event) => {
    if (event.event === "Started") {
      total = event.data.contentLength ?? null;
      onProgress?.({ kind: "started", total });
    } else if (event.event === "Progress") {
      downloaded += event.data.chunkLength;
      onProgress?.({ kind: "progress", downloaded, total });
    } else if (event.event === "Finished") {
      onProgress?.({ kind: "finished" });
    }
  });
  await relaunch();
}

export function formatMs(ms: number | null): string {
  if (ms === null) return "—";
  if (ms < 1) return "<1 ms";
  if (ms < 10) return `${ms.toFixed(1)} ms`;
  return `${Math.round(ms)} ms`;
}

export function relativeTime(epochMs: number | null, nowMs = Date.now()): string {
  if (!epochMs) return "never";
  const seconds = Math.max(0, Math.round((nowMs - epochMs) / 1000));
  if (seconds < 5) return "just now";
  if (seconds < 60) return `${seconds}s ago`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} hr ago`;
  return `${Math.round(hours / 24)} d ago`;
}

export function clockTime(epochMs: number | null): string {
  if (!epochMs) return "—";
  return new Date(epochMs).toLocaleTimeString(undefined, {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

export function defaultTargets(gateway = "192.168.1.1"): Target[] {
  return DEFAULT_HOSTS.map((entry, index) => ({
    id: typeof crypto !== "undefined" && "randomUUID" in crypto ? crypto.randomUUID() : `seed-${index}`,
    label: entry.label,
    host: entry.host === "192.168.1.1" ? gateway : entry.host,
    intervalSecs: null,
    timeoutMs: null,
    enabled: true,
  }));
}

/* ------------------------------------------------------------------ */
/* Browser preview backend                                             */
/* ------------------------------------------------------------------ */

function baseFor(host: string): number {
  if (host === "127.0.0.1" || host === "localhost") return 0.6;
  if (host.endsWith(".1")) return 3.4;
  if (host === "1.1.1.1") return 14;
  if (host === "8.8.8.8") return 22;
  if (host === "9.9.9.9") return 27;
  if (host.includes("cloudflare")) return 33;
  if (host.includes("google")) return 42;
  return 36;
}

function seedSamples(base: number, count: number): Sample[] {
  const now = Date.now();
  const out: Sample[] = [];
  for (let i = count; i > 0; i -= 1) {
    const jitter = (Math.random() - 0.5) * base * 0.35;
    const ms = Math.random() < 0.02 ? null : Math.max(0.2, base + jitter);
    out.push({ t: now - i * 30_000, ms });
  }
  return out;
}

function median(values: number[]): number | null {
  if (!values.length) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}

function loadJson<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

const mock = {
  settings: { ...DEFAULT_SETTINGS, ...(loadJson<Settings>(SETTINGS_KEY) ?? {}) },
  targets:
    loadJson<Target[]>(TARGETS_KEY) ?? defaultTargets(),
  samples: {} as Record<string, Sample[]>,
  paused: false,
  listeners: new Set<(snapshot: Snapshot) => void>(),
  timer: null as number | null,
  emit() {
    const snapshot = buildMockSnapshot(this);
    for (const handler of this.listeners) handler(snapshot);
  },
  tick(force = false) {
    if (this.paused && !force) return;
    for (const target of this.targets) {
      if (!target.enabled) continue;
      const list = this.samples[target.id] ?? (this.samples[target.id] = []);
      const base = baseFor(target.host);
      const spike = Math.random() < 0.06;
      const fail = Math.random() < 0.015;
      const jitter = (Math.random() - 0.5) * base * 0.4;
      const ms = fail ? null : Math.max(0.2, base + jitter + (spike ? base * 3.5 : 0));
      list.push({ t: Date.now(), ms });
      if (list.length > 300) list.splice(0, list.length - 300);
    }
    this.emit();
  },
};

for (const target of mock.targets) {
  mock.samples[target.id] = seedSamples(baseFor(target.host), 80);
}

function buildMockSnapshot(state: typeof mock): Snapshot {
  const statuses: TargetStatus[] = state.targets.map((target) => {
    const list = state.samples[target.id] ?? [];
    const last = list[list.length - 1] ?? null;
    const successes = list.filter((s) => s.ms !== null).slice(-state.settings.medianWindow) as Array<Sample & { ms: number }>;
    const med = median(successes.map((s) => s.ms));
    const latest = last?.ms ?? null;
    const warm = successes.length < state.settings.medianWarmup;
    let stateName: TargetStatus["state"] = "pending";
    if (!target.enabled) stateName = "disabled";
    else if (!last) stateName = "pending";
    else if (latest === null) stateName = "down";
    else if (latest <= state.settings.greenMs) stateName = "ok";
    else if (latest <= state.settings.yellowMs) stateName = "slow";
    else stateName = "down";
    let deviation: TargetStatus["deviation"] = "normal";
    if (latest === null && last) deviation = "timeout";
    else if (warm) deviation = "warming";
    else if (latest !== null && med !== null && latest > med * state.settings.medianMultiplier && latest - med > state.settings.medianFloorMs) deviation = "spike";
    const interval = target.intervalSecs ?? state.settings.globalIntervalSecs;
    const ok = list.filter((sample) => sample.ms !== null).length;
    return {
      id: target.id,
      label: target.label,
      host: target.host,
      enabled: target.enabled,
      state: stateName,
      latestMs: latest,
      medianMs: med,
      deviation,
      checkedAt: last?.t ?? null,
      resolvedIp: target.host.match(/^\d+\.\d+\.\d+\.\d+$/) ? target.host : null,
      intervalSecs: interval,
      samples: list.slice(-60),
      message: latest === null && last ? "Timed out" : null,
      sampleCount: successes.length,
      nextCheckAt: last ? Math.max(Date.now(), last.t + interval * 1000) : Date.now(),
      totals: {
        sent: list.length,
        ok,
        failed: list.length - ok,
        slow: list.filter((sample) => sample.ms !== null && sample.ms > state.settings.greenMs).length,
      },
    };
  });

  return {
    targets: statuses,
    definitions: state.targets,
    summary: summarize(statuses, state.paused),
    settings: state.settings,
    app: mockAppInfo,
    paused: state.paused,
  };
}

const mockAppInfo: AppInfo = {
  version: __APP_VERSION__,
  os: "web",
  repoUrl: REPO_URL,
  tauri: false,
};

export function summarize(statuses: TargetStatus[], paused: boolean): Summary {
  const enabled = statuses.filter((s) => s.enabled);
  const healthy = enabled.filter((s) => s.state === "ok").length;
  const slow = enabled.filter((s) => s.state === "slow").length;
  const down = enabled.filter((s) => s.state === "down").length;
  const values = enabled.filter((s) => s.latestMs !== null).map((s) => s.latestMs as number);
  const worst = enabled
    .filter((s) => s.latestMs !== null)
    .sort((a, b) => (b.latestMs as number) - (a.latestMs as number))[0];
  const checked = enabled
    .map((s) => s.checkedAt)
    .filter((value): value is number => typeof value === "number")
    .sort((a, b) => b - a)[0];
  return {
    total: statuses.length,
    healthy,
    slow,
    down,
    disabled: statuses.length - enabled.length,
    paused,
    avgMs: values.length ? values.reduce((a, b) => a + b, 0) / values.length : null,
    worstLabel: worst?.label ?? null,
    worstMs: worst?.latestMs ?? null,
    lastCheckedAt: checked ?? null,
  };
}

async function mockSnapshot(): Promise<Snapshot> {
  if (mock.timer === null) {
    mock.timer = window.setInterval(() => mock.tick(), 4000);
  }
  return buildMockSnapshot(mock);
}
