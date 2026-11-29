<script setup lang="ts">
import { computed, ref, watch } from "vue";
import Icon from "./Icon.vue";
import ToggleSwitch from "./ToggleSwitch.vue";
import type { Settings, Target } from "../lib/types";

const props = defineProps<{
  target: Target | null;
  settings: Settings;
  saving?: boolean;
  error?: string | null;
}>();

const emit = defineEmits<{
  (event: "save", target: Target): void;
  (event: "close"): void;
  (event: "delete", id: string): void;
}>();

const label = ref("");
const host = ref("");
const enabled = ref(true);
const intervalChoice = ref("default");
const customInterval = ref(String(props.settings.globalIntervalSecs));
const timeout = ref<string | number>("");
const localError = ref<string | null>(null);
const confirmingDelete = ref(false);

const isNew = computed(() => !props.target);
const presetIntervals = new Set(["5", "10", "15", "30", "60", "120", "300"]);

watch(
  () => props.target,
  (target) => {
    localError.value = null;
    confirmingDelete.value = false;
    if (!target) {
      label.value = "";
      host.value = "";
      enabled.value = true;
      intervalChoice.value = "default";
      customInterval.value = String(props.settings.globalIntervalSecs);
      timeout.value = "";
      return;
    }
    label.value = target.label;
    host.value = target.host;
    enabled.value = target.enabled;
    if (target.intervalSecs === null) {
      intervalChoice.value = "default";
    } else if (presetIntervals.has(String(target.intervalSecs))) {
      intervalChoice.value = String(target.intervalSecs);
    } else {
      intervalChoice.value = "custom";
    }
    customInterval.value = String(target.intervalSecs ?? props.settings.globalIntervalSecs);
    timeout.value = target.timeoutMs === null ? "" : String(target.timeoutMs);
  },
  { immediate: true },
);

const intervalValue = computed(() => {
  if (intervalChoice.value === "default") return props.settings.globalIntervalSecs;
  if (intervalChoice.value === "custom") {
    const value = Number(customInterval.value);
    return Number.isFinite(value) ? Math.round(value) : 0;
  }
  return Number(intervalChoice.value);
});

function onIntervalChange(): void {
  localError.value = null;
  if (intervalChoice.value !== "default" && intervalChoice.value !== "custom") {
    customInterval.value = intervalChoice.value;
  }
}

function validate(): string | null {
  const value = host.value.trim();
  if (!value) return "Enter a hostname or IP address.";
  if (value.length > 253) return "Hostname is too long.";
  if (value.startsWith("-")) return "Hostname cannot start with a dash.";
  if (/\s/.test(value)) return "Hostname cannot contain spaces.";
  if (!/^[A-Za-z0-9._:[\]-]+$/.test(value)) return "Use only letters, numbers, dots, dashes, and colons.";
  if (label.value.trim().length > 60) return "Label must be 60 characters or fewer.";
  if (intervalValue.value < 5 || intervalValue.value > 3600) return "Interval must be between 5 and 3600 seconds.";
  const timeoutValue = String(timeout.value).trim() === "" ? props.settings.timeoutMs : Number(timeout.value);
  if (!Number.isFinite(timeoutValue) || timeoutValue < 200 || timeoutValue > 15000) {
    return "Timeout must be between 200 and 15000 ms.";
  }
  return null;
}

function submit(): void {
  const problem = validate();
  localError.value = problem;
  if (problem) return;
  const target: Target = {
    id: props.target?.id ?? crypto.randomUUID(),
    label: label.value.trim() || host.value.trim(),
    host: host.value.trim(),
    intervalSecs: intervalChoice.value === "default" ? null : intervalValue.value,
    timeoutMs: String(timeout.value).trim() === "" ? null : Math.round(Number(timeout.value)),
    enabled: enabled.value,
  };
  emit("save", target);
}

function remove(): void {
  if (!props.target) return;
  if (!confirmingDelete.value) {
    confirmingDelete.value = true;
    return;
  }
  emit("delete", props.target.id);
}
</script>

<template>
  <div class="absolute inset-0 z-20 flex justify-end overflow-hidden rounded-[20px]">
    <button
      type="button"
      aria-label="Close editor"
      class="absolute inset-0 bg-shell/70 backdrop-blur-[1px]"
      @click="emit('close')"
    />

    <section class="animate-slide relative flex h-full w-[330px] flex-col border-l border-line bg-panel">
      <header class="flex shrink-0 items-center justify-between border-b border-line px-4 py-3">
        <div>
          <h2 class="text-[14px] font-semibold tracking-[-0.01em] text-ink">
            {{ isNew ? "Add target" : "Edit target" }}
          </h2>
          <p class="mt-0.5 text-[10px] text-faint">
            {{ isNew ? "ICMP ping with a rolling median" : `Every ${target?.intervalSecs ?? settings.globalIntervalSecs}s` }}
          </p>
        </div>
        <button
          type="button"
          aria-label="Close"
          class="grid h-7 w-7 place-items-center rounded-lg text-muted transition-colors hover:bg-brand-soft hover:text-brand"
          @click="emit('close')"
        >
          <Icon name="close" :size="14" />
        </button>
      </header>

      <div class="min-h-0 flex-1 space-y-4 overflow-y-auto px-4 py-4">
        <div>
          <label class="mb-1.5 block text-[10px] font-medium uppercase tracking-[0.08em] text-muted" for="target-label">
            Label <span class="font-normal normal-case tracking-normal text-faint">optional</span>
          </label>
          <input
            id="target-label"
            v-model="label"
            class="field"
            type="text"
            maxlength="60"
            placeholder="Google DNS"
            spellcheck="false"
          />
        </div>

        <div>
          <label class="mb-1.5 block text-[10px] font-medium uppercase tracking-[0.08em] text-muted" for="target-host">
            Hostname or IP
          </label>
          <input
            id="target-host"
            v-model="host"
            class="field font-mono text-[12px]"
            type="text"
            maxlength="253"
            placeholder="8.8.8.8 or example.com"
            spellcheck="false"
            autocomplete="off"
            @keydown.enter.prevent="submit"
          />
          <p class="mt-1.5 text-[9.5px] leading-4 text-faint">
            Hostnames are resolved before each ping. IPv4 and IPv6 are supported.
          </p>
        </div>

        <div>
          <label class="mb-1.5 block text-[10px] font-medium uppercase tracking-[0.08em] text-muted" for="target-interval">
            Check interval
          </label>
          <div class="flex items-center gap-2">
            <select id="target-interval" v-model="intervalChoice" class="field flex-1" @change="onIntervalChange">
              <option value="default">Default · {{ settings.globalIntervalSecs }} s</option>
              <option value="5">Every 5 s</option>
              <option value="10">Every 10 s</option>
              <option value="15">Every 15 s</option>
              <option value="30">Every 30 s</option>
              <option value="60">Every 60 s</option>
              <option value="120">Every 2 min</option>
              <option value="300">Every 5 min</option>
              <option value="custom">Custom…</option>
            </select>
            <div v-if="intervalChoice === 'custom'" class="flex w-[92px] items-center gap-1.5">
              <input
                v-model="customInterval"
                class="field px-2 text-center tabular-nums"
                type="number"
                min="5"
                max="3600"
                @input="localError = null"
              />
              <span class="text-[10px] text-faint">s</span>
            </div>
          </div>
        </div>

        <div>
          <label class="mb-1.5 block text-[10px] font-medium uppercase tracking-[0.08em] text-muted" for="target-timeout">
            Timeout <span class="font-normal normal-case tracking-normal text-faint">optional</span>
          </label>
          <div class="flex items-center gap-2">
            <input
              id="target-timeout"
              v-model="timeout"
              class="field flex-1 tabular-nums"
              type="number"
              min="200"
              max="15000"
              step="100"
              :placeholder="`Default · ${settings.timeoutMs} ms`"
              @input="localError = null"
            />
            <span class="text-[10px] text-faint">ms</span>
          </div>
        </div>

        <div class="flex items-center justify-between rounded-xl border border-line bg-panel-soft px-3 py-2.5">
          <div>
            <p class="text-[11.5px] font-medium text-ink">Enabled</p>
            <p class="mt-0.5 text-[9.5px] text-faint">Include this target in each sweep.</p>
          </div>
          <ToggleSwitch v-model="enabled" />
        </div>

        <p v-if="localError || error" class="rounded-lg border border-danger-line bg-danger-soft px-2.5 py-2 text-[10.5px] leading-4 text-danger">
          {{ localError ?? error }}
        </p>
      </div>

      <footer class="shrink-0 border-t border-line px-4 py-3">
        <div class="flex items-center justify-between gap-2">
          <button
            v-if="!isNew"
            type="button"
            class="flex h-8 items-center gap-1.5 rounded-lg px-2 text-[11px] font-medium transition-colors"
            :class="confirmingDelete ? 'bg-danger text-on-danger hover:bg-danger-strong' : 'text-danger hover:bg-danger-soft'"
            @click="remove"
          >
            <Icon name="trash" :size="13" />
            {{ confirmingDelete ? "Confirm delete" : "Delete" }}
          </button>
          <span v-else class="text-[9.5px] text-faint">Runs locally. No cloud.</span>

          <div class="flex items-center gap-2">
            <button
              type="button"
              class="h-8 rounded-lg border border-line bg-panel px-3 text-[11px] font-medium text-muted transition-colors hover:bg-fill"
              @click="emit('close')"
            >
              Cancel
            </button>
            <button
              type="button"
              class="flex h-8 items-center gap-1.5 rounded-lg bg-brand px-3 text-[11px] font-medium text-on-brand transition-colors hover:bg-brand-strong disabled:opacity-60"
              :disabled="saving"
              @click="submit"
            >
              <Icon v-if="saving" name="refresh" :size="12" class="animate-spin" />
              <Icon v-else name="check" :size="12" />
              {{ saving ? "Saving…" : "Save" }}
            </button>
          </div>
        </div>
      </footer>
    </section>
  </div>
</template>
