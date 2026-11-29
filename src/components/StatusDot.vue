<script setup lang="ts">
import type { DotState } from "../lib/types";

withDefaults(
  defineProps<{
    state: DotState;
    size?: number;
    ring?: boolean;
    title?: string;
  }>(),
  { size: 10, ring: false, title: undefined },
);

const color: Record<DotState, string> = {
  ok: "bg-positive",
  slow: "bg-warn",
  down: "bg-danger",
  pending: "bg-dot-pending",
  paused: "bg-dot-pending",
  disabled: "bg-dot-disabled",
};
</script>

<template>
  <span
    class="inline-flex shrink-0 rounded-full"
    :class="ring ? 'p-[3px]' : ''"
    :style="{ width: `${size + (ring ? 6 : 0)}px`, height: `${size + (ring ? 6 : 0)}px` }"
    :title="title"
  >
    <span
      class="block rounded-full"
      :class="[color[state], state === 'ok' ? 'shadow-[0_0_0_3px_rgba(23,163,94,0.12)]' : '']"
      :style="{ width: `${size}px`, height: `${size}px` }"
    />
  </span>
</template>
