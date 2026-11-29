<script setup lang="ts">
import { ref } from "vue";
import Icon from "./Icon.vue";
import TargetRow from "./TargetRow.vue";
import type { FocusStyle, TargetStatus } from "../lib/types";

const props = defineProps<{
  targets: TargetStatus[];
  focusedId: string | null;
  focusStyle?: FocusStyle;
  filterActive: boolean;
  emptyKind: "none" | "filter";
  showTotals?: boolean;
  historyHours?: number;
  greenMs?: number;
}>();

const emit = defineEmits<{
  (event: "edit", id: string): void;
  (event: "add"): void;
  (event: "reorder", sourceId: string, targetId: string): void;
}>();

const draggingId = ref<string | null>(null);
const overId = ref<string | null>(null);

function onDragStart(event: DragEvent, id: string): void {
  if (props.filterActive) {
    event.preventDefault();
    return;
  }
  draggingId.value = id;
  event.dataTransfer?.setData("text/plain", id);
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
}

function onDragOver(event: DragEvent, id: string): void {
  if (!draggingId.value || draggingId.value === id) return;
  event.preventDefault();
  overId.value = id;
}

function onDrop(event: DragEvent, id: string): void {
  event.preventDefault();
  const sourceId = draggingId.value;
  draggingId.value = null;
  overId.value = null;
  if (!sourceId || sourceId === id) return;
  emit("reorder", sourceId, id);
}

function onDragEnd(): void {
  draggingId.value = null;
  overId.value = null;
}
</script>

<template>
  <div class="min-h-0 flex-1 overflow-y-auto pr-0.5">
    <div v-if="targets.length" class="divide-y divide-line-soft">
      <div
        v-for="status in targets"
        :key="status.id"
        class="relative"
        :class="overId === status.id ? 'before:absolute before:inset-x-2 before:-top-px before:z-10 before:h-[2px] before:rounded-full before:bg-brand' : ''"
        @dragover="onDragOver($event, status.id)"
        @dragleave="overId === status.id ? (overId = null) : undefined"
        @drop="onDrop($event, status.id)"
        @dragstart="onDragStart($event, status.id)"
        @dragend="onDragEnd"
      >
        <TargetRow
          :status="status"
          :dragging="draggingId === status.id"
          :focused="status.id === focusedId"
          :focus-style="focusStyle"
          :show-totals="showTotals"
          :history-hours="historyHours"
          :green-ms="greenMs"
          @edit="emit('edit', status.id)"
        />
      </div>
    </div>

    <div v-else class="flex h-full flex-col items-center justify-center px-6 pb-6 text-center">
      <span class="grid h-11 w-11 place-items-center rounded-2xl border border-line bg-panel-soft text-faint">
        <Icon name="wifi" :size="19" />
      </span>
      <p class="mt-3 text-[12px] font-medium text-ink">
        {{ emptyKind === "filter" ? "No targets in this view" : "No targets yet" }}
      </p>
      <p class="mt-1 max-w-[240px] text-[10.5px] leading-4 text-faint">
        {{ emptyKind === "filter" ? "Try a different filter or add a new target." : "Add a hostname or IP address to start measuring response times." }}
      </p>
      <button
        type="button"
        class="mt-3 flex h-8 items-center gap-1.5 rounded-lg border border-line bg-panel px-3 text-[11px] font-medium text-ink transition-colors hover:bg-brand-soft"
        @click="emit('add')"
      >
        <Icon name="plus" :size="12" />
        Add target
      </button>
    </div>
  </div>
</template>
