<script setup lang="ts">
defineProps<{ name: string }>()
const paths: Record<string, string> = {
  workbench: 'M4 5h16v11H4z M8 20h8 M12 16v4 M7 11h2l2-3 2 5 2-3h2',
  models: 'M4 4h7v7H4z M14 4h6v7h-6z M4 14h7v6H4z M14 14h6v6h-6z',
  resources: 'M12 3v12 M7 10l5 5 5-5 M4 16v5h16v-5',
  settings: 'M4 7h16 M4 17h16 M9 4v6 M15 14v6',
  arrow: 'M5 12h14 M14 7l5 5-5 5',
  plus: 'M12 5v14 M5 12h14',
  play: 'M8 5l11 7-11 7z',
  stop: 'M6 6h12v12H6z',
  search: 'M10 17a7 7 0 1 0 0-14 7 7 0 0 0 0 14 M15 15l6 6',
  refresh: 'M20 8A8 8 0 1 0 20 16 M20 3v5h-5',
  close: 'M6 6l12 12 M18 6L6 18',
  audio: 'M4 10v4 M8 6v12 M12 3v18 M16 7v10 M20 10v4',
}
</script>
<template><svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path :d="paths[name] || paths.audio" /></svg></template>
