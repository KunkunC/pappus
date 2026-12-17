<script setup lang="ts">
defineProps<{ name: string; size?: number }>();
const paths: Record<string, string> = {
  connection: "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0 M3 12h18 M12 3c-5 4-5 14 0 18 5-4 5-14 0-18Z",
  servers:
    "M9 4a3 3 0 1 0 6 0 3 3 0 0 0-6 0Z M2 19a3 3 0 1 0 6 0 3 3 0 0 0-6 0Z M16 19a3 3 0 1 0 6 0 3 3 0 0 0-6 0Z M12 7v5H5v4 M12 12h7v4",
  subscriptions: "M7 18a1 1 0 1 1-2 0 1 1 0 0 1 2 0 M5 11a8 8 0 0 1 8 8 M5 4a15 15 0 0 1 15 15",
  settings:
    "M10 3h4l.7 2.4 1.8.8L19 5l2 3.5-1.8 1.8v3.4l1.8 1.8-2 3.5-2.5-1.2-1.8.8L14 21h-4l-.7-2.4-1.8-.8L5 19l-2-3.5 1.8-1.8v-3.4L3 8.5 5 5l2.5 1.2 1.8-.8L10 3Z M15.4 12a3.4 3.4 0 1 1-6.8 0 3.4 3.4 0 0 1 6.8 0",
  logs: "M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2Z M7 9l3 3-3 3 M13 15h4",
  power: "M12 2v10 M6.5 5.5a9 9 0 1 0 11 0",
  plus: "M12 5v14M5 12h14",
  close: "m6 6 12 12M6 18 18 6",
  chevron: "m9 6 6 6-6 6",
  check: "m4 12 5 5L20 6",
  up: "M12 20V4 M5 11l7-7 7 7",
  down: "M12 4v16m-7-7 7 7 7-7",
  edit: "m15 5 4 4 M3 21l5-1L21 7l-4-4L4 16Z",
  trash: "M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7",
  refresh: "M20 9a8.5 8.5 0 1 0 0 6 M20 4v5h-5",
  search: "M17 10.5a6.5 6.5 0 1 1-13 0 6.5 6.5 0 1 1 13 0 M15 15l6 6",
  qr: "M3 3h7v7H3Z M14 3h7v7h-7Z M3 14h7v7H3Z M14 14h3v3h-3Z M21 14v4h-1M14 21h3M21 21h-.01",
  speed: "M3 18a10 10 0 1 1 18 0 M12 15l5-6 M7 18h10",
  copy: "M8 8h12v13H8ZM16 5V3H4v13h1",
  link: "M10 13a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-2 2 M14 11a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7l2-2",
  pause: "M8 5v14M16 5v14",
  play: "M6 4v16l14-8Z",
  eye: "M2 12Q12-4 22 12Q12 28 2 12Z M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
  hidden: "M3 3l18 18 M6 7q-2 2-4 5 6 9 14 6M9 5q7-2 13 7l-3 4",
  clock: "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M12 7v5l4 2",
  computer: "M3 4h18v13H3z M8 21h8M12 17v4",
  box: "m12 2 9 5v10l-9 5-9-5V7z M3 7l9 5 9-5 M12 12v10",
  wave: "M2 12h4l4-9 4 18 4-9h4",
  swap: "M4 8h16l-4-4M20 16H4l4 4",
  shield: "M12 2l8 3v6c0 5-3 8-8 11-5-3-8-6-8-11V5Z M8 11l3 3 5-5",
};
</script>
<template>
  <svg
    :width="size ?? 17"
    :height="size ?? 17"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path :d="paths[name]" />
  </svg>
</template>
