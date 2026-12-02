<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "../lib/api";

const props = withDefaults(
  defineProps<{
    minimizeToTray?: boolean;
    paused?: boolean;
  }>(),
  { minimizeToTray: false, paused: false },
);

const win = isTauri ? getCurrentWindow() : null;
const appVersion = __APP_VERSION__;

function minimize(): void {
  if (!win) return;
  if (props.minimizeToTray) {
    void win.hide();
    return;
  }
  void win.minimize();
}

function toggleMaximize(): void {
  void win?.toggleMaximize();
}

function close(): void {
  void win?.close();
}
</script>

<template>
  <header
    data-tauri-drag-region
    class="flex h-10 shrink-0 select-none items-center justify-between pl-3 pr-1"
    @dblclick="toggleMaximize"
  >
    <div data-tauri-drag-region class="flex min-w-0 items-center gap-2">
      <span class="grid h-[22px] w-[22px] shrink-0 place-items-center rounded-[6px] bg-brand">
        <svg viewBox="0 0 24 24" class="h-3.5 w-3.5" fill="none" stroke="var(--color-on-brand)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
          <path d="M2.5 12h4l2.2-5 3.2 10 2.4-5h7.2" />
        </svg>
      </span>
      <span class="truncate text-[12.5px] font-medium tracking-[-0.01em] text-ink/85">Pingy Fingers</span>
      <span class="rounded-[4px] border border-brand-line bg-brand-soft px-1 py-px text-[9.5px] font-medium tracking-[0.02em] text-brand">
        v{{ appVersion }}
      </span>
      <span
        v-if="paused"
        class="rounded-[4px] border border-line bg-fill px-1 py-px text-[9px] font-medium tracking-[0.02em] text-muted"
      >
        PAUSED
      </span>
    </div>

    <div class="flex items-center">
      <button
        type="button"
        :aria-label="minimizeToTray ? 'Minimize to system tray' : 'Minimize'"
        :title="minimizeToTray ? 'Minimize to system tray' : 'Minimize'"
        class="grid h-8 w-9 place-items-center rounded-md text-muted transition-colors duration-100 hover:bg-brand-soft hover:text-brand"
        @click="minimize"
      >
        <svg viewBox="0 0 24 24" class="h-3.5 w-3.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
          <path d="M5 12h14" />
        </svg>
      </button>
      <button
        type="button"
        aria-label="Maximize"
        title="Maximize"
        class="grid h-8 w-9 place-items-center rounded-md text-muted transition-colors duration-100 hover:bg-brand-soft hover:text-brand"
        @click="toggleMaximize"
      >
        <svg viewBox="0 0 24 24" class="h-3 w-3" fill="none" stroke="currentColor" stroke-width="1.6">
          <rect x="5.5" y="5.5" width="13" height="13" rx="1.8" />
        </svg>
      </button>
      <button
        type="button"
        aria-label="Close"
        title="Quit Pingy Fingers"
        class="grid h-8 w-9 place-items-center rounded-md text-muted transition-colors duration-100 hover:bg-danger hover:text-on-danger"
        @click="close"
      >
        <svg viewBox="0 0 24 24" class="h-3.5 w-3.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
          <path d="M6 6l12 12M18 6L6 18" />
        </svg>
      </button>
    </div>
  </header>
</template>
