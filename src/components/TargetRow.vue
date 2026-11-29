<script setup lang="ts">
import { computed } from "vue";
import StatusDot from "./StatusDot.vue";
import Sparkline from "./Sparkline.vue";
import { formatMs, relativeTime } from "../lib/api";
import type { DotState, FocusStyle, TargetStatus } from "../lib/types";

const props = withDefaults(
  defineProps<{
    status: TargetStatus;
    dragging?: boolean;
    focused?: boolean;
    focusStyle?: FocusStyle;
    showTotals?: boolean;
    historyHours?: number;
    greenMs?: number;
  }>(),
  {
    dragging: false,
    focused: false,
    focusStyle: "border",
    showTotals: false,
    historyHours: 24,
    greenMs: 100,
  },
);

const emit = defineEmits<{
  (event: "edit"): void;
  (event: "dragstart", dragEvent: DragEvent): void;
  (event: "dragend"): void;
}>();

const latencyColor = computed(() => {
  if (props.status.state === "down") return "text-danger";
  if (props.status.state === "slow") return "text-warn";
  if (props.status.state === "pending") return "text-faint";
  return "text-ink";
});

const medianTitle = computed(() => {
  const status = props.status;
  switch (status.deviation) {
    case "timeout":
      return "Median check · last response timed out";
    case "warming":
      return `Median check · warming up (${status.sampleCount} samples)`;
    case "spike":
      return `Median check · spike: ${formatMs(status.latestMs)} vs ${formatMs(status.medianMs)} median`;
    default:
      return `Median check · within baseline (median ${formatMs(status.medianMs)})`;
  }
});

const deviationState = computed<DotState>(() => {
  if (props.status.deviation === "spike") return "slow";
  if (props.status.deviation === "timeout") return "down";
  if (props.status.deviation === "warming") return "pending";
  return "ok";
});

const stateBadge = computed(() => {
  if (!props.status.enabled) return "off";
  if (props.status.state === "down") return props.status.latestMs === null ? "timeout" : "very slow";
  if (props.status.state === "slow") return "slow";
  return "";
});

const badgeClass = computed(() => {
  if (!props.status.enabled) return "border-line bg-fill text-muted";
  if (props.status.state === "down") return "border-danger-line bg-danger-soft text-danger";
  return "border-warn-line bg-warn-soft text-warn";
});

const totals = computed(
  () => props.status.totals ?? { sent: 0, ok: 0, failed: 0, slow: 0 },
);
const windowLabel = computed(() => {
  const hours = props.historyHours;
  if (hours >= 48 && hours % 24 === 0) return `${hours / 24}d`;
  return `${hours}h`;
});
const sentTitle = computed(
  () => `Pings sent in the last ${windowLabel.value}: every probe recorded for ${props.status.label}.`,
);
const okTitle = computed(
  () => `Successful responses in the last ${windowLabel.value}: replies received from ${props.status.label}.`,
);
const failedTitle = computed(
  () => `Failed responses in the last ${windowLabel.value}: timeouts, DNS failures, and unreachable replies.`,
);
const slowTitle = computed(
  () => `Slow responses in the last ${windowLabel.value}: successful replies slower than ${props.greenMs} ms, including very slow replies.`,
);

function count(value: number): string {
  return value.toLocaleString();
}

const rowTitle = computed(() => {
  const s = props.status;
  const parts = [`${s.label} (${s.host})`];
  if (!s.enabled) parts.push("Disabled");
  if (s.resolvedIp && s.resolvedIp !== s.host) parts.push(`Resolved ${s.resolvedIp}`);
  if (s.checkedAt) parts.push(`Checked ${relativeTime(s.checkedAt)}`);
  parts.push(`Every ${s.intervalSecs}s`);
  if (s.message) parts.push(s.message);
  if (props.showTotals) {
    parts.push(
      `${windowLabel.value}: ${s.totals.sent} sent · ${s.totals.ok} ok · ${s.totals.failed} failed · ${s.totals.slow} slow`,
    );
  }
  parts.push("Click to edit · drag to reorder");
  return parts.join(" · ");
});

const rowClass = computed(() => {
  const classes: string[] = [];
  if (props.dragging) classes.push("opacity-40");
  if (props.focused && props.focusStyle === "border") {
    classes.push(
      "bg-brand-soft hover:bg-brand-soft before:pointer-events-none before:absolute before:inset-0 before:rounded-[10px] before:border before:border-brand-line before:content-['']",
    );
  } else {
    classes.push("hover:bg-fill-soft");
    if (props.focused) {
      classes.push(
        "after:pointer-events-none after:absolute after:inset-x-2 after:bottom-0 after:h-[2px] after:rounded-full after:bg-brand after:content-['']",
      );
    }
  }
  return classes;
});

function onDragStart(event: DragEvent): void {
  event.dataTransfer?.setData("text/plain", props.status.id);
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
  emit("dragstart", event);
}
</script>

<template>
  <div
    class="group relative flex cursor-default items-start gap-2 rounded-[10px] px-2 py-2 transition-colors duration-100"
    :class="rowClass"
    :title="rowTitle"
    draggable="true"
    @click="emit('edit')"
    @dragstart="onDragStart"
    @dragend="emit('dragend')"
  >
    <span
      class="mt-[9px] flex h-3 w-1.5 shrink-0 flex-col items-center justify-between opacity-0 transition-opacity duration-100 group-hover:opacity-100"
      aria-hidden="true"
    >
      <span v-for="n in 3" :key="n" class="h-[2px] w-[2px] rounded-full bg-dot-idle" />
    </span>

    <div class="mt-[7px]">
      <StatusDot
        :state="status.state"
        :size="10"
        :title="status.message ?? status.state"
        :ring="status.state === 'ok'"
      />
    </div>

    <div class="min-w-0 flex-1">
      <div class="flex items-center justify-between gap-2">
        <div class="flex min-w-0 items-center gap-1.5">
          <span
            class="truncate text-[12.5px] font-medium leading-5 tracking-[-0.005em]"
            :class="status.enabled ? 'text-ink' : 'text-muted'"
          >
            {{ status.label }}
          </span>
          <span
            v-if="stateBadge"
            class="shrink-0 rounded-[3px] border px-1 py-px text-[8.5px] font-medium uppercase tracking-[0.04em]"
            :class="badgeClass"
          >
            {{ stateBadge }}
          </span>
        </div>

        <div class="flex shrink-0 items-center gap-1.5">
          <span
            class="text-[12.5px] font-medium tabular-nums leading-5"
            :class="latencyColor"
          >
            {{ status.state === "pending" ? "—" : formatMs(status.latestMs) }}
          </span>
          <StatusDot
            :state="deviationState"
            :size="6"
            :title="medianTitle"
          />
        </div>
      </div>

      <div class="mt-0.5 flex items-center justify-between gap-2">
        <div class="flex min-w-0 items-center gap-1 text-[9.5px] leading-4 text-faint">
          <span class="truncate font-mono">{{ status.host }}</span>
          <span class="text-faint-line">·</span>
          <span class="shrink-0 tabular-nums">{{ status.intervalSecs }}s</span>
          <template v-if="status.resolvedIp && status.resolvedIp !== status.host">
            <span class="text-faint-line">·</span>
            <span class="truncate font-mono opacity-80">{{ status.resolvedIp }}</span>
          </template>
        </div>

        <div class="flex shrink-0 items-center gap-1.5">
          <Sparkline :samples="status.samples" :state="status.state" :width="46" :height="15" />
          <span class="w-[44px] text-right text-[9px] tabular-nums text-faint">
            {{ status.medianMs === null ? "med —" : `med ${Math.round(status.medianMs)}` }}
          </span>
        </div>
      </div>

      <div
        v-if="showTotals"
        class="mt-1 flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[9px] leading-4 text-faint"
      >
        <span
          class="shrink-0 rounded-[3px] border border-line bg-fill-soft px-1 text-[8px] font-medium text-muted"
          :title="`Rolling history window: last ${windowLabel}`"
        >
          {{ windowLabel }}
        </span>
        <span class="tabular-nums" :title="sentTitle">
          <span class="font-medium text-ink">{{ count(totals.sent) }}</span> sent
        </span>
        <span class="text-faint-line">·</span>
        <span class="tabular-nums" :title="okTitle">
          <span class="font-medium text-positive">{{ count(totals.ok) }}</span> ok
        </span>
        <span class="text-faint-line">·</span>
        <span class="tabular-nums" :title="failedTitle">
          <span class="font-medium" :class="totals.failed ? 'text-danger' : ''">{{ count(totals.failed) }}</span> failed
        </span>
        <span class="text-faint-line">·</span>
        <span class="tabular-nums" :title="slowTitle">
          <span class="font-medium" :class="totals.slow ? 'text-warn' : ''">{{ count(totals.slow) }}</span> slow
        </span>
      </div>
    </div>
  </div>
</template>
