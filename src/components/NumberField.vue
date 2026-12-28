<script setup lang="ts">
defineProps<{ modelValue: number; label: string; hint?: string; min?: number; max?: number; step?: number; unit?: string; disabled?: boolean }>()
const emit = defineEmits<{ 'update:modelValue': [value: number] }>()
function update(event: Event) {
  const value = (event.target as HTMLInputElement).valueAsNumber
  if (Number.isFinite(value)) emit('update:modelValue', value)
}
</script>
<template>
  <label class="field"><span>{{ label }} <small v-if="unit">{{ unit }}</small></span><input type="number" :value="modelValue" :min="min" :max="max" :step="step ?? 1" :disabled="disabled" required @input="update" /><small v-if="hint" class="muted">{{ hint }}</small></label>
</template>
