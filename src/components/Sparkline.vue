<script setup lang="ts">
import { computed } from "vue";
import type { Sample, TargetStatus } from "../lib/types";

const props = withDefaults(
  defineProps<{
    samples: Sample[];
    state: TargetStatus["state"];
    width?: number;
    height?: number;
  }>(),
  { width: 66, height: 22 },
);

const stroke = computed(() => {
  if (props.state === "down") return "var(--color-danger)";
  if (props.state === "slow") return "var(--color-warn)";
  return "var(--color-positive)";
});

const geometry = computed(() => {
  const samples = props.samples.slice(-48);
  if (!samples.length) return { line: "", area: "", ticks: [] as Array<{ x: number; y: number }> };
  const values = samples.filter((sample) => sample.ms !== null).map((sample) => sample.ms as number);
  const max = Math.max(10, ...values) * 1.12;
  const stepX = samples.length > 1 ? props.width / (samples.length - 1) : props.width;
  const points: Array<{ x: number; y: number; ok: boolean }> = [];
  const ticks: Array<{ x: number; y: number }> = [];
  samples.forEach((sample, index) => {
    const x = index * stepX;
    if (sample.ms === null) {
      ticks.push({ x, y: props.height - 2 });
      return;
    }
    const y = props.height - 3 - Math.min(1, sample.ms / max) * (props.height - 7);
    points.push({ x, y, ok: true });
  });
  if (!points.length) return { line: "", area: "", ticks };
  const line = points.map((point, index) => `${index === 0 ? "M" : "L"}${point.x.toFixed(1)} ${point.y.toFixed(1)}`).join(" ");
  const first = points[0];
  const last = points[points.length - 1];
  const area = `${line} L${last.x.toFixed(1)} ${props.height - 2} L${first.x.toFixed(1)} ${props.height - 2} Z`;
  return { line, area, ticks };
});
</script>

<template>
  <svg
    :width="width"
    :height="height"
    :viewBox="`0 0 ${width} ${height}`"
    fill="none"
    aria-hidden="true"
    class="overflow-visible"
  >
    <path v-if="geometry.area" :d="geometry.area" fill="var(--color-positive)" opacity="0.07" />
    <path
      v-if="geometry.line"
      :d="geometry.line"
      :stroke="stroke"
      stroke-width="1.35"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
    <rect
      v-for="(tick, index) in geometry.ticks"
      :key="index"
      :x="tick.x - 0.5"
      :y="height - 5"
      width="1.4"
      height="3"
      rx="0.7"
      fill="var(--color-danger)"
      opacity="0.7"
    />
  </svg>
</template>
