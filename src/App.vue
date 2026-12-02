<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import TitleBar from "./components/TitleBar.vue";
import StatusDot from "./components/StatusDot.vue";
import Icon from "./components/Icon.vue";
import TargetList from "./components/TargetList.vue";
import TargetEditor from "./components/TargetEditor.vue";
import SettingsPanel from "./components/SettingsPanel.vue";
import {
  checkForUpdate,
  clockTime,
  formatMs,
  getSnapshot,
  installUpdate,
  isTauri,
  listenSnapshot,
  openReleases,
  openRepo,
  pingNow,
  relativeTime,
  saveSettings,
  saveTargets,
  setPaused,
  setWindowFocused,
  shouldStartHidden,
  clearHistory,
} from "./lib/api";
import {
  DEFAULT_SETTINGS,
  type Settings,
  type Snapshot,
  type Target,
  type TargetStatus,
  type UiScale,
  type UpdateInfo,
} from "./lib/types";

type Filter = "all" | "attention" | "down";
type SortKey = "custom" | "name" | "last" | "median";

const SORT_STORAGE_KEY = "pingy-fingers:sort";

function readSort(): SortKey {
  const stored = localStorage.getItem(SORT_STORAGE_KEY);
  return stored === "name" || stored === "last" || stored === "median" ? stored : "custom";
}

const snapshot = ref<Snapshot | null>(null);
const settingsOpen = ref(false);
const filter = ref<Filter>("all");
const sort = ref<SortKey>(readSort());
const now = ref(Date.now());
const refreshing = ref(false);
const savingSettings = ref(false);
const savingTarget = ref(false);
const editorError = ref<string | null>(null);
const editingId = ref<string | null | undefined>(undefined);
const updateInfo = ref<UpdateInfo | null>(null);
const updateBusy = ref<"idle" | "checking" | "downloading">("idle");
const updatePercent = ref<number | null>(null);
const updateError = ref<string | null>(null);
const updateDismissed = ref(false);

const win = isTauri ? getCurrentWindow() : null;
let unlistenStatus: (() => void) | null = null;
let unlistenFocus: (() => void) | null = null;
let tickTimer: number | undefined;
let updateTimer: number | undefined;
let refreshTimer: number | undefined;
let saveToken = 0;

const settings = computed(() => snapshot.value?.settings ?? DEFAULT_SETTINGS);
const statuses = computed(() => snapshot.value?.targets ?? []);
const summary = computed(() => snapshot.value?.summary);
const app = computed(
  () =>
    snapshot.value?.app ?? {
      version: __APP_VERSION__,
      os: "web",
      repoUrl: "",
      tauri: false,
    },
);
const paused = computed(() => snapshot.value?.paused ?? false);

const darkMedia = window.matchMedia("(prefers-color-scheme: dark)");
const systemDark = ref(darkMedia.matches);
const resolvedTheme = computed<"light" | "dark">(() => {
  const mode = settings.value.theme;
  if (mode === "light" || mode === "dark") return mode;
  return systemDark.value ? "dark" : "light";
});

const UI_ZOOM: Record<UiScale, number> = { compact: 1, normal: 1.25, large: 1.5 };
const staggerCount = computed(
  () =>
    (snapshot.value?.definitions ?? []).filter(
      (target) => target.enabled && target.intervalSecs === null,
    ).length,
);

function onSystemTheme(event: MediaQueryListEvent): void {
  systemDark.value = event.matches;
}

function applyChrome(theme: "light" | "dark"): void {
  document.documentElement.classList.toggle("dark", theme === "dark");
  document.documentElement.style.colorScheme = theme;
  if (win) {
    const mode = settings.value.theme;
    void win.setTheme(mode === "light" || mode === "dark" ? mode : null).catch(() => {});
  }
}

async function applyUiScale(): Promise<void> {
  const zoom = UI_ZOOM[settings.value.uiScale] ?? 1;
  if (isTauri) {
    try {
      await getCurrentWebview().setZoom(zoom);
    } catch {
      /* keep the previous zoom */
    }
  } else {
    document.documentElement.style.zoom = String(zoom);
  }
}

watch(resolvedTheme, applyChrome, { immediate: true });
watch(() => settings.value.uiScale, () => void applyUiScale(), { immediate: true });

const overall = computed<"ok" | "slow" | "down" | "pending" | "paused">(() => {
  if (paused.value) return "paused";
  const s = summary.value;
  if (!s) return "pending";
  if (s.down > 0) return "down";
  if (s.slow > 0) return "slow";
  if (enabledCount.value === 0) return "pending";
  if (statuses.value.some((target) => target.enabled && target.state === "pending")) return "pending";
  return "ok";
});

const hero = computed(() => {
  if (paused.value) {
    return {
      label: "Monitoring paused",
      detail: "Resume from the toolbar or the tray menu.",
      tone: "muted" as const,
    };
  }
  const s = summary.value;
  if (!s) {
    return { label: "Starting monitor…", detail: "Preparing the first sweep.", tone: "muted" as const };
  }
  if (s.total === 0) {
    return {
      label: "No targets yet",
      detail: "Add a hostname or IP address to start measuring.",
      tone: "muted" as const,
    };
  }
  if (s.disabled === s.total) {
    return {
      label: "All targets are disabled",
      detail: "Enable a target, or add a new one, to resume monitoring.",
      tone: "muted" as const,
    };
  }
  if (s.down > 0) {
    return {
      label: `${s.down} ${s.down === 1 ? "target needs" : "targets need"} attention`,
      detail: "A target timed out or sits far above the normal threshold.",
      tone: "danger" as const,
    };
  }
  if (s.slow > 0) {
    return {
      label: `${s.slow} ${s.slow === 1 ? "target is" : "targets are"} responding slowly`,
      detail: "Still online, but above the normal threshold.",
      tone: "warn" as const,
    };
  }
  if (s.total > 0 && statuses.value.every((target) => !target.enabled || target.state === "pending")) {
    return { label: "Measuring response times…", detail: "The first results land in a moment.", tone: "muted" as const };
  }
  return {
    label: "All systems normal",
    detail: "Every enabled target is responding within its threshold.",
    tone: "ok" as const,
  };
});

const enabledCount = computed(() => statuses.value.filter((target) => target.enabled).length);
const focusedId = computed<string | null>(() => {
  if (paused.value) return null;
  let next: TargetStatus | null = null;
  for (const target of statuses.value) {
    if (!target.enabled || target.nextCheckAt === null) continue;
    if (!next || target.nextCheckAt < (next.nextCheckAt ?? Number.POSITIVE_INFINITY)) {
      next = target;
    }
  }
  return next?.id ?? null;
});
const healthyCount = computed(() => summary.value?.healthy ?? 0);
const filterCounts = computed(() => ({
  all: statuses.value.length,
  attention: statuses.value.filter((target) => target.state === "slow" || target.state === "down").length,
  down: statuses.value.filter((target) => target.state === "down").length,
}));

const filters: Array<{ id: Filter; label: string }> = [
  { id: "all", label: "All" },
  { id: "attention", label: "Attention" },
  { id: "down", label: "Down" },
];

const manualOrder = computed(() => sort.value === "custom" && filter.value === "all");

function metric(value: number | null): number {
  return value === null ? Number.POSITIVE_INFINITY : value;
}

function byLabel(a: TargetStatus, b: TargetStatus): number {
  return a.label.localeCompare(b.label, undefined, { sensitivity: "base", numeric: true });
}

const visibleTargets = computed(() => {
  const filtered =
    filter.value === "attention"
      ? statuses.value.filter((target) => target.state === "slow" || target.state === "down")
      : filter.value === "down"
        ? statuses.value.filter((target) => target.state === "down")
        : statuses.value;
  if (sort.value === "custom") return filtered;
  const list = [...filtered];
  if (sort.value === "name") {
    list.sort((a, b) => byLabel(a, b) || a.host.localeCompare(b.host));
  } else if (sort.value === "last") {
    list.sort((a, b) => metric(a.latestMs) - metric(b.latestMs) || byLabel(a, b));
  } else {
    list.sort((a, b) => metric(a.medianMs) - metric(b.medianMs) || byLabel(a, b));
  }
  return list;
});

watch(sort, (value) => {
  localStorage.setItem(SORT_STORAGE_KEY, value);
});

const editingTarget = computed<Target | null>(() => {
  if (editingId.value === undefined || editingId.value === null) return null;
  return snapshot.value?.definitions.find((target) => target.id === editingId.value) ?? null;
});

const editorOpen = computed(() => editingId.value !== undefined);

const lastChecked = computed(() => relativeTime(summary.value?.lastCheckedAt ?? null, now.value));
const storageLabel = computed(() => `Local · ${settings.value.historyHours} h history`);

const heroTone = computed(() => {
  if (hero.value.tone === "danger") return "border-danger-line bg-danger-soft";
  if (hero.value.tone === "warn") return "border-warn-line bg-warn-soft";
  if (hero.value.tone === "ok") return "border-positive-line bg-positive-soft";
  return "border-line bg-fill-soft";
});

const heroAccent = computed(() => {
  if (hero.value.tone === "danger") return "text-danger";
  if (hero.value.tone === "warn") return "text-warn";
  if (hero.value.tone === "ok") return "text-positive";
  return "text-muted";
});

function applySnapshot(value: Snapshot): void {
  snapshot.value = value;
}

async function load(): Promise<void> {
  try {
    applySnapshot(await getSnapshot());
  } catch {
    /* keep the previous snapshot */
  }
}

async function updateSettings(patch: Partial<Settings>): Promise<void> {
  if (!snapshot.value) return;
  snapshot.value.settings = { ...snapshot.value.settings, ...patch };
  const token = ++saveToken;
  savingSettings.value = true;
  try {
    const saved = await saveSettings(snapshot.value.settings);
    if (token === saveToken && snapshot.value) snapshot.value.settings = saved;
  } catch {
    if (token === saveToken) await load();
  } finally {
    if (token === saveToken) savingSettings.value = false;
  }
}

async function persistTargets(targets: Target[]): Promise<boolean> {
  savingTarget.value = true;
  editorError.value = null;
  try {
    await saveTargets(targets);
    await load();
    return true;
  } catch (error) {
    editorError.value = String(error).replace(/^Error:\s*/, "");
    return false;
  } finally {
    savingTarget.value = false;
  }
}

async function onSaveTarget(target: Target): Promise<void> {
  const current = snapshot.value?.definitions ?? [];
  const exists = current.some((entry) => entry.id === target.id);
  const next = exists
    ? current.map((entry) => (entry.id === target.id ? target : entry))
    : [...current, target];
  if (await persistTargets(next)) {
    editingId.value = undefined;
  }
}

async function onDeleteTarget(id: string): Promise<void> {
  const next = (snapshot.value?.definitions ?? []).filter((target) => target.id !== id);
  if (await persistTargets(next)) {
    editingId.value = undefined;
  }
}

async function onReorder(sourceId: string, targetId: string): Promise<void> {
  const list = [...(snapshot.value?.definitions ?? [])];
  const from = list.findIndex((target) => target.id === sourceId);
  const to = list.findIndex((target) => target.id === targetId);
  if (from < 0 || to < 0) return;
  const [moved] = list.splice(from, 1);
  list.splice(to, 0, moved);
  await persistTargets(list);
}

function openNew(): void {
  editorError.value = null;
  editingId.value = null;
}

function openEdit(id: string): void {
  editorError.value = null;
  editingId.value = id;
}

function closeEditor(): void {
  editingId.value = undefined;
  editorError.value = null;
}

async function refresh(): Promise<void> {
  if (refreshing.value) return;
  refreshing.value = true;
  try {
    await pingNow();
  } finally {
    window.clearTimeout(refreshTimer);
    refreshTimer = window.setTimeout(() => (refreshing.value = false), 700);
  }
}

async function togglePause(): Promise<void> {
  try {
    await setPaused(!paused.value);
    await load();
  } catch {
    /* keep the current state */
  }
}

async function onClearHistory(): Promise<void> {
  try {
    await clearHistory();
    await load();
  } catch {
    /* ignore */
  }
}

function dismissUpdate(): void {
  updateDismissed.value = true;
}

async function checkUpdates(manual = false): Promise<void> {
  if (!isTauri) {
    if (manual) updateError.value = "Updates are checked in the desktop app only.";
    return;
  }
  if (updateBusy.value !== "idle") return;
  updateBusy.value = "checking";
  updateError.value = null;
  try {
    const found = await checkForUpdate(app.value.os);
    updateInfo.value = found;
    updateDismissed.value = false;
    localStorage.setItem("pingy-fingers:last-update-check", String(Date.now()));
    if (manual && !found) updateError.value = null;
  } catch (error) {
    if (manual) updateError.value = String(error).replace(/^Error:\s*/, "");
  } finally {
    updateBusy.value = "idle";
  }
}

async function installFoundUpdate(): Promise<void> {
  if (app.value.os !== "windows") {
    await openReleases();
    return;
  }
  updateBusy.value = "downloading";
  updateError.value = null;
  updatePercent.value = 0;
  try {
    await installUpdate((progress) => {
      if (progress.kind === "started") updatePercent.value = progress.total ? 0 : null;
      if (progress.kind === "progress") {
        updatePercent.value = progress.total
          ? Math.min(100, Math.round((progress.downloaded / progress.total) * 100))
          : null;
      }
    });
  } catch (error) {
    updateError.value = String(error).replace(/^Error:\s*/, "");
    updateBusy.value = "idle";
  }
}

function runUpdateSchedule(): void {
  if (!isTauri || !settings.value.autoUpdate) return;
  const last = Number(localStorage.getItem("pingy-fingers:last-update-check") ?? 0);
  const intervalMs = settings.value.updateIntervalHours * 3_600_000;
  if (Date.now() - last >= intervalMs) void checkUpdates(false);
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") {
    if (editorOpen.value) {
      closeEditor();
      return;
    }
    if (settingsOpen.value) {
      settingsOpen.value = false;
      return;
    }
  }
  const mod = event.ctrlKey || event.metaKey;
  if (mod && event.key.toLowerCase() === "r") {
    event.preventDefault();
    void refresh();
  }
  if (mod && event.key === ",") {
    event.preventDefault();
    settingsOpen.value = !settingsOpen.value;
  }
  if (mod && event.key.toLowerCase() === "n") {
    event.preventDefault();
    openNew();
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  darkMedia.addEventListener("change", onSystemTheme);
  tickTimer = window.setInterval(() => (now.value = Date.now()), 4000);

  unlistenStatus = await listenSnapshot(applySnapshot);
  await load();

  if (win) {
    try {
      if (!(await shouldStartHidden())) {
        await win.show();
        await win.setFocus();
      }
    } catch {
      /* leave the window hidden if the startup flag cannot be read */
    }
    try {
      unlistenFocus = await win.onFocusChanged(({ payload }) => {
        void setWindowFocused(payload);
      });
      void setWindowFocused(await win.isFocused());
    } catch {
      /* notifications fall back to always-on */
    }
  } else {
    window.addEventListener("focus", () => void setWindowFocused(true));
    window.addEventListener("blur", () => void setWindowFocused(false));
  }

  if (settings.value.autoUpdate && settings.value.checkUpdatesOnLaunch) {
    window.setTimeout(() => void checkUpdates(false), 2500);
  }
  updateTimer = window.setInterval(runUpdateSchedule, 10 * 60_000);
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
  darkMedia.removeEventListener("change", onSystemTheme);
  window.clearInterval(tickTimer);
  window.clearInterval(updateTimer);
  window.clearTimeout(refreshTimer);
  unlistenStatus?.();
  unlistenFocus?.();
});
</script>

<template>
  <div class="flex h-full flex-col overflow-hidden rounded-[12px] border border-line bg-shell">
    <TitleBar :minimize-to-tray="settings.minimizeToTray" :paused="paused" />

    <main class="relative mx-1.5 mb-1.5 flex min-h-0 flex-1 flex-col rounded-[20px] border border-line bg-panel px-4 pb-2.5 pt-3">
      <template v-if="snapshot">
        <template v-if="!settingsOpen">
          <div class="flex shrink-0 items-center justify-between gap-2">
            <div class="flex min-w-0 items-center gap-1.5 text-[10px]">
              <StatusDot
                :state="overall === 'paused' ? 'paused' : overall === 'pending' ? 'pending' : overall"
                :size="7"
              />
              <span class="truncate text-muted">
                {{ paused ? "Paused" : overall === "down" ? "Attention needed" : overall === "slow" ? "Degraded" : overall === "pending" ? "Starting…" : "Monitoring" }}
              </span>
              <span class="text-faint-line">·</span>
              <span class="truncate text-faint">{{ enabledCount }} targets · {{ lastChecked }}</span>
            </div>

            <div class="flex shrink-0 items-center gap-1">
              <button
                type="button"
                :aria-label="paused ? 'Resume monitoring' : 'Pause monitoring'"
                :title="paused ? 'Resume monitoring' : 'Pause monitoring'"
                class="grid h-7 w-7 place-items-center rounded-lg border border-line bg-panel text-muted transition-colors hover:border-brand-line hover:bg-brand-soft hover:text-brand"
                @click="togglePause"
              >
                <Icon :name="paused ? 'play' : 'pause'" :size="12" :stroke="1.9" />
              </button>
              <button
                type="button"
                aria-label="Check all targets now"
                title="Check all now (Ctrl+R)"
                class="grid h-7 w-7 place-items-center rounded-lg border border-line bg-panel text-muted transition-colors hover:border-brand-line hover:bg-brand-soft hover:text-brand"
                @click="refresh"
              >
                <Icon name="refresh" :size="12" :class="refreshing ? 'animate-spin' : ''" />
              </button>
              <button
                type="button"
                aria-label="Settings"
                title="Settings (Ctrl+,)"
                class="grid h-7 w-7 place-items-center rounded-lg border border-line bg-panel text-muted transition-colors hover:border-brand-line hover:bg-brand-soft hover:text-brand"
                @click="settingsOpen = true"
              >
                <Icon name="settings" :size="12" />
              </button>
            </div>
          </div>

          <section class="mt-2.5 shrink-0 rounded-2xl border px-3.5 pb-2.5 pt-3" :class="heroTone">
            <div class="flex items-start justify-between gap-3">
              <div class="min-w-0">
                <span class="text-[9px] font-medium uppercase tracking-[0.13em]" :class="heroAccent">Network health</span>
                <h1 class="mt-1 text-[19px] font-semibold leading-[1.25] tracking-[-0.025em]" :class="heroAccent">
                  {{ hero.label }}
                </h1>
                <p class="mt-1 max-w-[290px] text-[10px] leading-4 text-muted">{{ hero.detail }}</p>
              </div>
              <div class="mt-0.5 flex shrink-0 flex-col items-end gap-1">
                <span class="rounded-[5px] border border-panel/80 bg-panel/70 px-1.5 py-0.5 text-[8.5px] font-medium uppercase tracking-[0.06em] text-muted">
                  {{ paused ? "paused" : "live" }}
                </span>
                <span class="text-[8.5px] tabular-nums text-faint">{{ clockTime(summary?.lastCheckedAt ?? null) }}</span>
              </div>
            </div>

            <div class="mt-2.5 grid grid-cols-3 divide-x divide-split border-t border-split pt-2">
              <div class="pr-2">
                <p class="text-[8.5px] uppercase tracking-[0.08em] text-faint">Average</p>
                <p class="mt-0.5 text-[13px] font-medium tabular-nums" :class="heroAccent">{{ formatMs(summary?.avgMs ?? null) }}</p>
              </div>
              <div class="px-2">
                <p class="text-[8.5px] uppercase tracking-[0.08em] text-faint">Worst</p>
                <p class="mt-0.5 truncate text-[13px] font-medium tabular-nums" :class="heroAccent" :title="summary?.worstLabel ?? undefined">
                  {{ formatMs(summary?.worstMs ?? null) }}
                </p>
              </div>
              <div class="pl-2">
                <p class="text-[8.5px] uppercase tracking-[0.08em] text-faint">Healthy</p>
                <p class="mt-0.5 text-[13px] font-medium tabular-nums" :class="heroAccent">{{ healthyCount }}/{{ enabledCount }}</p>
              </div>
            </div>
          </section>

          <div
            v-if="updateInfo && !updateDismissed"
            class="animate-in mt-2 flex shrink-0 items-center gap-2 rounded-xl border border-brand-line bg-brand-soft px-2.5 py-1.5"
          >
            <Icon name="download" :size="13" class="text-brand" />
            <p class="min-w-0 flex-1 truncate text-[10px] text-brand">
              Pingy Fingers <span class="font-medium">{{ updateInfo.version }}</span> is available
            </p>
            <button
              type="button"
              class="rounded-md bg-brand px-2 py-1 text-[9px] font-medium text-on-brand transition-colors hover:bg-brand-strong"
              @click="installFoundUpdate"
            >
              {{ app.os === "windows" ? "Install" : "Get it" }}
            </button>
            <button
              type="button"
              aria-label="Dismiss update"
              class="grid h-5 w-5 place-items-center rounded-md text-brand/70 hover:bg-panel hover:text-brand"
              @click="dismissUpdate"
            >
              <Icon name="close" :size="10" />
            </button>
          </div>

          <div class="mt-2.5 flex shrink-0 items-center justify-between gap-2">
            <div class="flex items-center gap-0.5 rounded-lg bg-fill-soft p-0.5">
              <button
                v-for="item in filters"
                :key="item.id"
                type="button"
                class="flex h-7 items-center gap-1 rounded-[7px] px-2 text-[10px] font-medium transition-colors"
                :class="filter === item.id ? 'bg-panel text-ink shadow-[0_0_0_1px_var(--color-line)]' : 'text-muted hover:text-ink'"
                @click="filter = item.id"
              >
                {{ item.label }}
                <span class="text-[8.5px] tabular-nums" :class="filter === item.id ? 'text-faint' : 'text-faint'">
                  {{ filterCounts[item.id] }}
                </span>
              </button>
            </div>

            <div class="flex shrink-0 items-center gap-1">
              <label
                class="relative flex h-7 items-center rounded-lg border border-line bg-panel text-muted transition-colors focus-within:border-brand-line hover:border-brand-line"
                title="Sort targets by custom drag order, name, last response time, or median response time"
              >
                <Icon name="chart" :size="10" class="ml-1.5" />
                <select
                  v-model="sort"
                  aria-label="Sort targets"
                  class="h-full cursor-pointer appearance-none rounded-lg bg-transparent pl-1 pr-4 text-[10px] font-medium text-ink outline-none"
                >
                  <option value="custom">Custom</option>
                  <option value="name">Name</option>
                  <option value="last">Last ping</option>
                  <option value="median">Median</option>
                </select>
                <Icon name="chevron-down" :size="9" class="pointer-events-none absolute right-1 text-faint" />
              </label>

              <button
                type="button"
                class="flex h-7 shrink-0 items-center gap-1 rounded-lg bg-brand px-2.5 text-[10px] font-medium text-on-brand transition-colors hover:bg-brand-strong"
                title="Add target (Ctrl+N)"
                @click="openNew"
              >
                <Icon name="plus" :size="11" :stroke="2" />
                Add target
              </button>
            </div>
          </div>

          <div class="mt-1.5 flex min-h-0 flex-1 flex-col">
            <TargetList
              :targets="visibleTargets"
              :focused-id="focusedId"
              :focus-style="settings.focusStyle"
              :filter-active="!manualOrder"
              :empty-kind="statuses.length ? 'filter' : 'none'"
              :show-totals="settings.showPingTotals"
              :history-hours="settings.historyHours"
              :green-ms="settings.greenMs"
              @edit="openEdit"
              @add="openNew"
              @reorder="onReorder"
            />
          </div>

          <footer class="mt-1 flex shrink-0 items-center justify-between gap-2 border-t border-line pt-1.5 text-[8.5px] text-faint">
            <span class="inline-flex min-w-0 items-center gap-1">
              <Icon name="shield" :size="10" class="shrink-0 text-brand" />
              <span class="truncate">{{ storageLabel }}</span>
            </span>
            <button
              type="button"
              class="inline-flex min-w-0 items-center gap-1 transition-colors hover:text-brand"
              title="Open the repository on GitHub"
              @click="openRepo"
            >
              <span class="truncate">github.com/krisstianseyer/pingy-fingers</span>
              <Icon name="external" :size="9" class="shrink-0" />
            </button>
          </footer>
        </template>

        <SettingsPanel
          v-else
          :settings="settings"
          :saving="savingSettings"
          :app="app"
          :stagger-count="staggerCount"
          :update-info="updateInfo"
          :update-busy="updateBusy"
          :update-percent="updatePercent"
          :update-error="updateError"
          @close="settingsOpen = false"
          @update="updateSettings"
          @clear-history="onClearHistory"
          @check-update="checkUpdates(true)"
          @install-update="installFoundUpdate"
          @open-releases="openReleases"
        />

        <TargetEditor
          v-if="editorOpen"
          :key="editingId ?? 'new'"
          :target="editingTarget"
          :settings="settings"
          :saving="savingTarget"
          :error="editorError"
          @save="onSaveTarget"
          @close="closeEditor"
          @delete="onDeleteTarget"
        />
      </template>

      <div v-else class="flex h-full flex-col items-center justify-center gap-2">
        <span class="relative grid h-10 w-10 place-items-center rounded-2xl border border-brand-line bg-brand-soft text-brand">
          <Icon name="wifi" :size="18" />
        </span>
        <p class="text-[11px] text-faint">Starting monitor…</p>
      </div>
    </main>
  </div>
</template>
