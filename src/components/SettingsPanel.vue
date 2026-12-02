<script setup lang="ts">
import { computed, ref } from "vue";
import Icon from "./Icon.vue";
import ToggleSwitch from "./ToggleSwitch.vue";
import type { AppInfo, Settings, UpdateInfo } from "../lib/types";

const props = defineProps<{
  settings: Settings;
  saving: boolean;
  app: AppInfo;
  staggerCount: number;
  updateInfo: UpdateInfo | null;
  updateBusy: "idle" | "checking" | "downloading";
  updatePercent: number | null;
  updateError: string | null;
}>();

const emit = defineEmits<{
  (event: "close"): void;
  (event: "update", patch: Partial<Settings>): void;
  (event: "clear-history"): void;
  (event: "check-update"): void;
  (event: "install-update"): void;
  (event: "open-releases"): void;
}>();

const confirmingClear = ref(false);
let clearTimer: number | undefined;

const canInstall = computed(() => props.app.os === "windows");

function patch(partial: Partial<Settings>): void {
  emit("update", partial);
}

function int(event: Event, min: number, max: number): number {
  const input = event.target as HTMLInputElement;
  let value = Math.round(Number(input.value));
  if (!Number.isFinite(value)) value = min;
  value = Math.min(max, Math.max(min, value));
  input.value = String(value);
  return value;
}

function decimal(event: Event, min: number, max: number): number {
  const input = event.target as HTMLInputElement;
  let value = Number(input.value);
  if (!Number.isFinite(value)) value = min;
  value = Math.min(max, Math.max(min, Math.round(value * 10) / 10));
  input.value = String(value);
  return value;
}

function askClear(): void {
  if (confirmingClear.value) {
    confirmingClear.value = false;
    window.clearTimeout(clearTimer);
    emit("clear-history");
    return;
  }
  confirmingClear.value = true;
  window.clearTimeout(clearTimer);
  clearTimer = window.setTimeout(() => (confirmingClear.value = false), 3000);
}

const progressLabel = computed(() => {
  if (props.updateBusy === "checking") return "Checking for updates…";
  if (props.updateBusy === "downloading") {
    return props.updatePercent === null ? "Downloading…" : `Downloading ${props.updatePercent}%`;
  }
  if (props.updateInfo) return `Version ${props.updateInfo.version} is available.`;
  return "Pingy Fingers is up to date.";
});

const themeOptions = [
  { id: "system", label: "System" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
] as const;

const scaleOptions = [
  { id: "compact", label: "Compact" },
  { id: "normal", label: "Normal" },
  { id: "large", label: "Large" },
] as const;

const focusOptions = [
  { id: "underline", label: "Underline" },
  { id: "border", label: "Border + fill" },
] as const;

const staggerGap = computed(() => {
  const count = Math.max(1, props.staggerCount);
  return Number((props.settings.globalIntervalSecs / count).toFixed(1));
});

const staggerHint = computed(() => {
  if (props.staggerCount < 2) return "One global entry — nothing to spread out";
  return `≈ one check every ${staggerGap.value}s across ${props.staggerCount} entries`;
});
</script>

<template>
  <div class="flex h-full min-h-0 flex-col">
    <header class="flex shrink-0 items-center justify-between gap-2">
      <div class="flex min-w-0 items-center gap-1.5">
        <button
          type="button"
          aria-label="Back"
          class="grid h-7 w-7 place-items-center rounded-lg text-muted transition-colors hover:bg-brand-soft hover:text-brand"
          @click="emit('close')"
        >
          <Icon name="chevron-left" :size="15" />
        </button>
        <h1 class="text-[17px] font-semibold tracking-[-0.02em] text-ink">Settings</h1>
        <span v-if="saving" class="text-[9.5px] text-faint">saving…</span>
      </div>
      <button
        type="button"
        class="flex h-7 items-center gap-1 rounded-lg border border-line bg-panel px-2 text-[10px] font-medium text-muted transition-colors hover:bg-fill"
        @click="emit('close')"
      >
        <Icon name="close" :size="11" />
        Done
      </button>
    </header>

    <div class="mt-3 min-h-0 flex-1 space-y-3 overflow-y-auto pb-2 pr-0.5">
      <section class="rounded-xl border border-line">
        <div class="px-3 pb-1 pt-2.5">
          <h2 class="text-[11.5px] font-semibold text-ink">Appearance</h2>
          <p class="mt-0.5 text-[9.5px] leading-4 text-faint">Dark mode uses a soft gray, never pure black.</p>
        </div>
        <div class="divide-y divide-line-soft px-3 pb-2">
          <div class="flex items-center justify-between gap-2 py-2" title="Follow the Windows theme, or force Light or Dark mode.">
            <div>
              <p class="text-[11px] font-medium text-ink">Theme</p>
              <p class="text-[9px] text-faint">System follows Windows</p>
            </div>
            <div class="flex items-center gap-0.5 rounded-lg bg-fill-soft p-0.5">
              <button
                v-for="option in themeOptions"
                :key="option.id"
                type="button"
                class="h-7 rounded-[6px] px-2 text-[10px] font-medium transition-colors"
                :class="
                  settings.theme === option.id
                    ? 'bg-panel text-ink shadow-[0_0_0_1px_var(--color-line)]'
                    : 'text-muted hover:text-ink'
                "
                @click="patch({ theme: option.id })"
              >
                {{ option.label }}
              </button>
            </div>
          </div>
          <div class="flex items-center justify-between gap-2 py-2" title="Scale the whole interface: Compact 100%, Normal 125%, Large 150%.">
            <div>
              <p class="text-[11px] font-medium text-ink">UI size</p>
              <p class="text-[9px] text-faint">Scales text and spacing</p>
            </div>
            <div class="flex items-center gap-0.5 rounded-lg bg-fill-soft p-0.5">
              <button
                v-for="option in scaleOptions"
                :key="option.id"
                type="button"
                class="h-7 rounded-[6px] px-2 text-[10px] font-medium transition-colors"
                :class="
                  settings.uiScale === option.id
                    ? 'bg-panel text-ink shadow-[0_0_0_1px_var(--color-line)]'
                    : 'text-muted hover:text-ink'
                "
                @click="patch({ uiScale: option.id })"
              >
                {{ option.label }}
              </button>
            </div>
          </div>
          <div class="flex items-center justify-between gap-2 py-2" title="Mark the target being checked, or next in line, with an underline or a border and tinted background.">
            <div>
              <p class="text-[11px] font-medium text-ink">Focus highlight</p>
              <p class="text-[9px] text-faint">Marks the active target</p>
            </div>
            <div class="flex items-center gap-0.5 rounded-lg bg-fill-soft p-0.5">
              <button
                v-for="option in focusOptions"
                :key="option.id"
                type="button"
                class="h-7 rounded-[6px] px-2 text-[10px] font-medium transition-colors"
                :class="
                  settings.focusStyle === option.id
                    ? 'bg-panel text-ink shadow-[0_0_0_1px_var(--color-line)]'
                    : 'text-muted hover:text-ink'
                "
                @click="patch({ focusStyle: option.id })"
              >
                {{ option.label }}
              </button>
            </div>
          </div>
        </div>
      </section>

      <section class="rounded-xl border border-line">
        <div class="px-3 pb-1 pt-2.5">
          <h2 class="text-[11.5px] font-semibold text-ink">Monitoring</h2>
          <p class="mt-0.5 text-[9.5px] leading-4 text-faint">Applied to every target unless it overrides the value.</p>
        </div>
        <div class="divide-y divide-line-soft px-3 pb-1">
          <div class="flex items-center justify-between gap-3 py-2" title="Seconds between checks for entries that use the global interval (5–3600).">
            <div>
              <p class="text-[11px] font-medium text-ink">Global interval</p>
              <p class="text-[9px] text-faint">Default time between sweeps</p>
            </div>
            <label class="flex items-center gap-1">
              <input
                class="field h-8 w-[64px] px-1.5 text-center text-[11px] tabular-nums"
                type="number"
                min="5"
                max="3600"
                :value="settings.globalIntervalSecs"
                @change="patch({ globalIntervalSecs: int($event, 5, 3600) })"
              />
              <span class="w-3 text-[9.5px] text-faint">s</span>
            </label>
          </div>

          <div class="flex items-center justify-between gap-3 py-2" title="Spread checks across the interval instead of pinging every entry at the same moment.">
            <div class="min-w-0">
              <p class="text-[11px] font-medium text-ink">Distribute checks evenly</p>
              <p class="text-[9px] text-faint">
                {{ settings.distributeChecks ? staggerHint : "All entries are checked at the same moment" }}
              </p>
            </div>
            <ToggleSwitch
              :model-value="settings.distributeChecks"
              @update:model-value="patch({ distributeChecks: $event })"
            />
          </div>

          <div class="flex items-center justify-between gap-3 py-2" title="Replies faster than this value turn the status dot green (10–5000 ms).">
            <div>
              <p class="text-[11px] font-medium text-ink">Green under</p>
              <p class="text-[9px] text-faint">Normal response</p>
            </div>
            <label class="flex items-center gap-1">
              <input
                class="field h-8 w-[64px] px-1.5 text-center text-[11px] tabular-nums"
                type="number"
                min="10"
                max="5000"
                step="10"
                :value="settings.greenMs"
                @change="patch({ greenMs: int($event, 10, 5000) })"
              />
              <span class="w-5 text-[9.5px] text-faint">ms</span>
            </label>
          </div>

          <div class="flex items-center justify-between gap-3 py-2" title="Replies between the green and yellow thresholds turn amber; slower replies turn red (20–10000 ms).">
            <div>
              <p class="text-[11px] font-medium text-ink">Yellow under</p>
              <p class="text-[9px] text-faint">Slower than normal</p>
            </div>
            <label class="flex items-center gap-1">
              <input
                class="field h-8 w-[64px] px-1.5 text-center text-[11px] tabular-nums"
                type="number"
                min="20"
                max="10000"
                step="10"
                :value="settings.yellowMs"
                @change="patch({ yellowMs: int($event, 20, 10000) })"
              />
              <span class="w-5 text-[9.5px] text-faint">ms</span>
            </label>
          </div>

          <div class="flex items-center justify-between gap-3 py-2" title="How long to wait for a reply before the target is marked down (500–15000 ms).">
            <div>
              <p class="text-[11px] font-medium text-ink">Timeout</p>
              <p class="text-[9px] text-faint">No reply is red</p>
            </div>
            <label class="flex items-center gap-1">
              <input
                class="field h-8 w-[64px] px-1.5 text-center text-[11px] tabular-nums"
                type="number"
                min="500"
                max="15000"
                step="100"
                :value="settings.timeoutMs"
                @change="patch({ timeoutMs: int($event, 500, 15000) })"
              />
              <span class="w-5 text-[9.5px] text-faint">ms</span>
            </label>
          </div>
        </div>
      </section>

      <section class="rounded-xl border border-line">
        <div class="px-3 pb-1 pt-2.5">
          <h2 class="text-[11.5px] font-semibold text-ink">Median baseline</h2>
          <p class="mt-0.5 text-[9.5px] leading-4 text-faint">
            The second dot turns yellow when the latest reply is significantly longer than the rolling median.
          </p>
        </div>
        <div class="divide-y divide-line-soft px-3 pb-1">
          <div class="flex items-center justify-between gap-3 py-2" title="Number of recent successful samples used for the rolling median (10–250).">
            <div>
              <p class="text-[11px] font-medium text-ink">Window</p>
              <p class="text-[9px] text-faint">Successful samples kept</p>
            </div>
            <label class="flex items-center gap-1">
              <input
                class="field h-8 w-[64px] px-1.5 text-center text-[11px] tabular-nums"
                type="number"
                min="10"
                max="250"
                :value="settings.medianWindow"
                @change="patch({ medianWindow: int($event, 10, 250) })"
              />
              <span class="w-9 text-[9.5px] text-faint">samp</span>
            </label>
          </div>
          <div class="flex items-center justify-between gap-3 py-2" title="Samples collected before the median comparison starts (3–50).">
            <div>
              <p class="text-[11px] font-medium text-ink">Warm-up</p>
              <p class="text-[9px] text-faint">Samples before the dot activates</p>
            </div>
            <label class="flex items-center gap-1">
              <input
                class="field h-8 w-[64px] px-1.5 text-center text-[11px] tabular-nums"
                type="number"
                min="3"
                max="50"
                :value="settings.medianWarmup"
                @change="patch({ medianWarmup: int($event, 3, 50) })"
              />
              <span class="w-8 text-[9.5px] text-faint">min</span>
            </label>
          </div>
          <div class="flex items-center justify-between gap-3 py-2" title="Latest reply divided by the median; above this ratio the second dot flags a spike (1.2–10).">
            <div>
              <p class="text-[11px] font-medium text-ink">Spike multiplier</p>
              <p class="text-[9px] text-faint">Latest ÷ median</p>
            </div>
            <label class="flex items-center gap-1">
              <input
                class="field h-8 w-[64px] px-1.5 text-center text-[11px] tabular-nums"
                type="number"
                min="1.2"
                max="10"
                step="0.1"
                :value="settings.medianMultiplier"
                @change="patch({ medianMultiplier: decimal($event, 1.2, 10) })"
              />
              <span class="w-8 text-[9.5px] text-faint">×</span>
            </label>
          </div>
          <div class="flex items-center justify-between gap-3 py-2" title="Extra milliseconds over the median required before a spike counts (0–2000 ms).">
            <div>
              <p class="text-[11px] font-medium text-ink">Minimum excess</p>
              <p class="text-[9px] text-faint">Avoids noise on very fast targets</p>
            </div>
            <label class="flex items-center gap-1">
              <input
                class="field h-8 w-[64px] px-1.5 text-center text-[11px] tabular-nums"
                type="number"
                min="0"
                max="2000"
                step="5"
                :value="settings.medianFloorMs"
                @change="patch({ medianFloorMs: int($event, 0, 2000) })"
              />
              <span class="w-5 text-[9.5px] text-faint">ms</span>
            </label>
          </div>
        </div>
      </section>

      <section class="rounded-xl border border-line">
        <div class="flex items-center justify-between px-3 py-2.5" title="Show a desktop notification when a target changes state.">
          <div>
            <h2 class="text-[11.5px] font-semibold text-ink">Desktop notifications</h2>
            <p class="mt-0.5 text-[9.5px] text-faint">Only on state changes. Never repeated.</p>
          </div>
          <ToggleSwitch
            :model-value="settings.notifications"
            @update:model-value="patch({ notifications: $event })"
          />
        </div>
        <div class="divide-y divide-line-soft border-t border-line px-3 pb-1" :class="settings.notifications ? '' : 'opacity-50'">
          <div class="flex items-center justify-between py-1.5" title="Notify when a target times out or stops responding.">
            <p class="text-[10.5px] text-ink">Target goes down or times out</p>
            <ToggleSwitch
              :model-value="settings.notifyDown"
              :disabled="!settings.notifications"
              @update:model-value="patch({ notifyDown: $event })"
            />
          </div>
          <div class="flex items-center justify-between py-1.5" title="Notify when a target that was down responds again.">
            <p class="text-[10.5px] text-ink">Target recovers</p>
            <ToggleSwitch
              :model-value="settings.notifyRecovery"
              :disabled="!settings.notifications"
              @update:model-value="patch({ notifyRecovery: $event })"
            />
          </div>
          <div class="flex items-center justify-between py-1.5" title="Notify when the latest reply is far above the rolling median.">
            <p class="text-[10.5px] text-ink">Latency spike vs median</p>
            <ToggleSwitch
              :model-value="settings.notifySpike"
              :disabled="!settings.notifications"
              @update:model-value="patch({ notifySpike: $event })"
            />
          </div>
          <div class="flex items-center justify-between py-1.5" title="Notify when a target crosses above the yellow threshold.">
            <p class="text-[10.5px] text-ink">Target becomes slow</p>
            <ToggleSwitch
              :model-value="settings.notifySlow"
              :disabled="!settings.notifications"
              @update:model-value="patch({ notifySlow: $event })"
            />
          </div>
          <div class="flex items-center justify-between py-1.5" title="Notify when the overall health summary turns amber or red.">
            <p class="text-[10.5px] text-ink">Overall summary changes</p>
            <ToggleSwitch
              :model-value="settings.notifySummary"
              :disabled="!settings.notifications"
              @update:model-value="patch({ notifySummary: $event })"
            />
          </div>
          <div class="flex items-center justify-between py-1.5" title="Skip notifications while the Pingy Fingers window has focus.">
            <div>
              <p class="text-[10.5px] text-ink">Suppress while window is focused</p>
              <p class="text-[9px] text-faint">Avoid interrupting you mid-task</p>
            </div>
            <ToggleSwitch
              :model-value="settings.suppressWhenFocused"
              :disabled="!settings.notifications"
              @update:model-value="patch({ suppressWhenFocused: $event })"
            />
          </div>
        </div>
      </section>

      <section class="rounded-xl border border-line">
        <div class="px-3 pb-1 pt-2.5">
          <h2 class="text-[11.5px] font-semibold text-ink">Startup & window</h2>
          <p class="mt-0.5 text-[9.5px] leading-4 text-faint">
            {{ app.os === "linux" ? "Uses XDG autostart on Linux." : "Starts with your Windows user session." }}
          </p>
        </div>
        <div class="divide-y divide-line-soft px-3 pb-1">
          <div class="flex items-center justify-between gap-3 py-2" title="Launch Pingy Fingers automatically when you sign in to this account.">
            <div>
              <p class="text-[11px] font-medium text-ink">Start at login</p>
              <p class="text-[9px] text-faint">No admin rights required</p>
            </div>
            <ToggleSwitch
              :model-value="settings.startOnLogin"
              @update:model-value="patch({ startOnLogin: $event })"
            />
          </div>
          <div class="flex items-center justify-between gap-3 py-2" :class="settings.startOnLogin ? '' : 'opacity-50'" title="Start monitoring without opening the window; use the tray icon to show it.">
            <div>
              <p class="text-[11px] font-medium text-ink">Start hidden in tray</p>
              <p class="text-[9px] text-faint">Monitor without opening a window</p>
            </div>
            <ToggleSwitch
              :model-value="settings.startHiddenAtLogin"
              :disabled="!settings.startOnLogin"
              @update:model-value="patch({ startHiddenAtLogin: $event })"
            />
          </div>
          <div class="flex items-center justify-between gap-3 py-2" title="Minimize hides the window in the tray instead of the taskbar.">
            <div>
              <p class="text-[11px] font-medium text-ink">Minimize to tray</p>
              <p class="text-[9px] text-faint">Off minimizes to the taskbar</p>
            </div>
            <ToggleSwitch
              :model-value="settings.minimizeToTray"
              @update:model-value="patch({ minimizeToTray: $event })"
            />
          </div>
        </div>
      </section>

      <section class="rounded-xl border border-line">
        <div class="px-3 pb-1 pt-2.5">
          <h2 class="text-[11.5px] font-semibold text-ink">Updates</h2>
          <p class="mt-0.5 text-[9.5px] leading-4 text-faint">Signed builds from GitHub Releases.</p>
        </div>
        <div class="divide-y divide-line-soft px-3 pb-2">
          <div class="flex items-center justify-between gap-3 py-2" title="Check GitHub Releases for new signed builds in the background.">
            <div>
              <p class="text-[11px] font-medium text-ink">Automatically check</p>
              <p class="text-[9px] text-faint">In the background</p>
            </div>
            <ToggleSwitch
              :model-value="settings.autoUpdate"
              @update:model-value="patch({ autoUpdate: $event })"
            />
          </div>
          <div class="flex items-center justify-between gap-3 py-2" :class="settings.autoUpdate ? '' : 'opacity-50'" title="Check for a newer version once per app launch.">
            <div>
              <p class="text-[11px] font-medium text-ink">Check on launch</p>
              <p class="text-[9px] text-faint">Once per session</p>
            </div>
            <ToggleSwitch
              :model-value="settings.checkUpdatesOnLaunch"
              :disabled="!settings.autoUpdate"
              @update:model-value="patch({ checkUpdatesOnLaunch: $event })"
            />
          </div>
          <div class="flex items-center justify-between gap-3 py-2" :class="settings.autoUpdate ? '' : 'opacity-50'" title="Hours between automatic update checks (1–168).">
            <div>
              <p class="text-[11px] font-medium text-ink">Check every</p>
              <p class="text-[9px] text-faint">Hours between checks</p>
            </div>
            <label class="flex items-center gap-1">
              <input
                class="field h-8 w-[54px] px-1.5 text-center text-[11px] tabular-nums"
                type="number"
                min="1"
                max="168"
                :value="settings.updateIntervalHours"
                :disabled="!settings.autoUpdate"
                @change="patch({ updateIntervalHours: int($event, 1, 168) })"
              />
              <span class="w-4 text-[9.5px] text-faint">h</span>
            </label>
          </div>

          <div class="py-2.5">
            <div class="flex items-center justify-between gap-2">
              <div class="min-w-0">
                <p class="text-[10.5px] text-ink">{{ progressLabel }}</p>
                <p v-if="updateError" class="mt-0.5 text-[9.5px] leading-4 text-danger">{{ updateError }}</p>
                <p v-else-if="!canInstall && updateInfo" class="mt-0.5 text-[9px] leading-4 text-faint">
                  Linux packages update through your package manager. Download from Releases.
                </p>
                <div
                  v-if="updateBusy === 'downloading' && updatePercent !== null"
                  class="mt-1.5 h-1 w-[180px] overflow-hidden rounded-full bg-fill"
                >
                  <div class="h-full rounded-full bg-brand transition-all" :style="{ width: `${updatePercent}%` }" />
                </div>
              </div>
              <div class="flex shrink-0 items-center gap-1.5">
                <button
                  v-if="updateInfo && canInstall"
                  type="button"
                  class="flex h-7 items-center gap-1 rounded-lg bg-brand px-2.5 text-[10px] font-medium text-on-brand hover:bg-brand-strong disabled:opacity-60"
                  :disabled="updateBusy === 'downloading'"
                  @click="emit('install-update')"
                >
                  <Icon name="download" :size="11" />
                  Install
                </button>
                <button
                  v-else-if="updateInfo"
                  type="button"
                  class="flex h-7 items-center gap-1 rounded-lg bg-brand px-2.5 text-[10px] font-medium text-on-brand hover:bg-brand-strong"
                  @click="emit('open-releases')"
                >
                  <Icon name="external" :size="11" />
                  Releases
                </button>
                <button
                  v-else
                  type="button"
                  class="flex h-7 items-center gap-1 rounded-lg border border-line bg-panel px-2.5 text-[10px] font-medium text-muted hover:bg-fill disabled:opacity-60"
                  :disabled="updateBusy !== 'idle'"
                  @click="emit('check-update')"
                >
                  <Icon name="refresh" :size="11" :class="updateBusy === 'checking' ? 'animate-spin' : ''" />
                  Check
                </button>
              </div>
            </div>
          </div>
        </div>
      </section>

      <section class="rounded-xl border border-line">
        <div class="px-3 pb-1 pt-2.5">
          <h2 class="text-[11.5px] font-semibold text-ink">History & data</h2>
          <p class="mt-0.5 text-[9.5px] leading-4 text-faint">Samples live in a local SQLite file. Nothing is uploaded.</p>
        </div>
        <div class="divide-y divide-line-soft px-3 pb-1">
          <div class="flex items-center justify-between gap-3 py-2" title="How many hours of latency samples to keep before pruning (1–168).">
            <div>
              <p class="text-[11px] font-medium text-ink">Keep history for</p>
              <p class="text-[9px] text-faint">Older samples are pruned</p>
            </div>
            <label class="flex items-center gap-1">
              <input
                class="field h-8 w-[54px] px-1.5 text-center text-[11px] tabular-nums"
                type="number"
                min="1"
                max="168"
                :value="settings.historyHours"
                @change="patch({ historyHours: int($event, 1, 168) })"
              />
              <span class="w-4 text-[9.5px] text-faint">h</span>
            </label>
          </div>
          <div class="flex items-center justify-between gap-3 py-2" title="Show each target's pings sent, successful responses, failed responses, and slow responses for the stored history window.">
            <div>
              <p class="text-[11px] font-medium text-ink">Show ping totals</p>
              <p class="text-[9px] text-faint">Sent · ok · failed · slow per target</p>
            </div>
            <ToggleSwitch
              :model-value="settings.showPingTotals"
              @update:model-value="patch({ showPingTotals: $event })"
            />
          </div>
          <div class="flex items-center justify-between gap-3 py-2" title="Delete every stored sample, resetting medians and sparklines.">
            <div>
              <p class="text-[11px] font-medium text-ink">Clear latency history</p>
              <p class="text-[9px] text-faint">Resets all medians and sparklines</p>
            </div>
            <button
              type="button"
              class="flex h-7 items-center gap-1 rounded-lg px-2 text-[10px] font-medium transition-colors"
              :class="confirmingClear ? 'bg-danger text-on-danger hover:bg-danger-strong' : 'border border-line bg-panel text-danger hover:bg-danger-soft'"
              @click="askClear"
            >
              <Icon name="trash" :size="11" />
              {{ confirmingClear ? "Confirm" : "Clear" }}
            </button>
          </div>
        </div>
      </section>

      <section class="rounded-xl border border-line px-3 py-2.5">
        <div class="flex items-center justify-between gap-2">
          <div class="flex min-w-0 items-center gap-2">
            <span class="grid h-8 w-8 shrink-0 place-items-center rounded-[9px] bg-brand text-on-brand">
              <svg viewBox="0 0 24 24" class="h-4 w-4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <path d="M2.5 12h4l2.2-5 3.2 10 2.4-5h7.2" />
              </svg>
            </span>
            <div class="min-w-0">
              <p class="text-[11px] font-medium text-ink">Pingy Fingers {{ app.version }}</p>
              <p class="truncate text-[9px] text-faint">{{ app.os === "linux" ? "Linux" : app.os === "windows" ? "Windows" : "Web preview" }} · ICMP via system ping</p>
            </div>
          </div>
          <button
            type="button"
            class="flex h-7 items-center gap-1 rounded-lg border border-line bg-panel px-2 text-[10px] font-medium text-muted transition-colors hover:bg-fill hover:text-brand"
            @click="emit('open-releases')"
          >
            <Icon name="external" :size="11" />
            GitHub
          </button>
        </div>
      </section>
    </div>
  </div>
</template>
