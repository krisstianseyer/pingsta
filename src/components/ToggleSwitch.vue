<script setup lang="ts">
defineProps<{
  modelValue: boolean;
  disabled?: boolean;
}>();

const emit = defineEmits<{
  (event: "update:modelValue", value: boolean): void;
}>();
</script>

<template>
  <button
    type="button"
    role="switch"
    :aria-checked="modelValue"
    :disabled="disabled"
    class="relative h-[22px] w-[38px] shrink-0 rounded-full border transition-colors duration-150 disabled:opacity-50"
    :class="modelValue ? 'border-brand bg-brand' : 'border-toggle-off-line bg-toggle-off'"
    @click="emit('update:modelValue', !modelValue)"
  >
    <span
      class="absolute top-[2px] block h-[16px] w-[16px] rounded-full bg-knob transition-transform duration-150"
      :class="modelValue ? 'translate-x-[18px]' : 'translate-x-[2px]'"
      :style="{ boxShadow: '0 1px 2px rgba(20, 25, 45, 0.18)' }"
    />
  </button>
</template>
