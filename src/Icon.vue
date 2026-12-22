<script setup lang="ts">
defineProps<{ name: string }>();
const paths: Record<string, string> = {
  eye: "M2 12Q12 -3 22 12Q12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
  hidden: "M3 3l18 18M10 5q7-1 12 7l-3 4M5 7l-3 5q6 9 14 6M10 10a3 3 0 0 0 4 4",
  panel:
    "M9 3v18M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z",
  mic: "M9 6a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0ZM5 11v1a7 7 0 0 0 14 0v-1M12 19v3",
  paperclip: "m8 13 6-6a3 3 0 0 1 4 4l-8 8a5 5 0 0 1-7-7l9-9",
  square: "M7 7h10v10H7Z",
  ellipsis: "M5 12h.01M12 12h.01M19 12h.01",
  settings: "M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7ZM9 3l-.7 2.1-2 .9-2.1-.6-1.8 3.1L4 10.2v3.6l-1.6 1.7L4.2 19l2.1-.6 2 .9L9 21h6l.7-1.7 2-.9 2.1.6 1.8-3.5-1.6-1.7v-3.6l1.6-1.7-1.8-3.1-2.1.6-2-.9L15 3Z",
  plus: "M12 5v14M5 12h14",
  search: "M16.5 16.5 21 21M18 11a7 7 0 1 1-14 0 7 7 0 0 1 14 0Z",
  clock: "M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z",
  play: "M8 5l11 7-11 7Z",
  volume: "M4 9v6h4l5 4V5L8 9ZM16.5 9a4 4 0 0 1 0 6M19 6.5a8 8 0 0 1 0 11",
  screen: "M3 4h18v12H3ZM8 20h8M12 16v4",
  apps: "M4 4h6v6H4ZM14 4h6v6h-6ZM4 14h6v6H4ZM14 14h6v6h-6Z",
  pointer: "m5 3 14 8-6 2-3 6Z",
  flow: "M4 4h6v5H4ZM14 15h6v5h-6ZM7 9v5a3.5 3.5 0 0 0 3.5 3.5H14",
  chat: "M21 11.5a8.5 8.5 0 0 1-8.5 8.5H5l-3 2V11.5a9.5 9.5 0 0 1 19 0Z",
  brain:
    "M9 18a4 4 0 0 1-6-3 4 4 0 0 1 0-6 4 4 0 0 1 6-4 3 3 0 0 1 6 0 4 4 0 0 1 6 4 4 4 0 0 1 0 6 4 4 0 0 1-6 3M12 4v16M7 9l2 2M15 14l2 2",
  users:
    "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M16 3a4 4 0 0 1 0 8M22 21v-2a4 4 0 0 0-3-3.87M13 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z",
  link: "M10 13a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-2 2M14 11a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7l2-2",
  arrow: "M12 19V5M5 12l7-7 7 7",
  chevron: "m8 10 4 4 4-4",
  close: "M6 6l12 12M6 18 18 6",
  sun: "M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5 19 19M5 19l1.5-1.5M17.5 6.5 19 5M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z",
  moon: "M20.8 13a9 9 0 0 1-9.8-9.8A9 9 0 1 0 20.8 13Z",
  spark: "m12 3 2.5 6.5L21 12l-6.5 2.5L12 21l-2.5-6.5L3 12l6.5-2.5Z",
  lock: "M7 10V7a5 5 0 0 1 10 0v3M5 10h14v11H5ZM12 14v3",
  cpu: "M8 8h8v8H8ZM5 5h14v14H5ZM9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3",
  trash: "M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7M14 10v7",
  refresh: "M20 7V3l-4 4M4 17v4l4-4M20 7a8 8 0 0 0-14-2M4 17a8 8 0 0 0 14 2",
  check: "m5 12 4 4L19 6",
  book: "M4 3h6a3 3 0 0 1 3 3v15a4 4 0 0 0-4-2H4ZM20 3h-4a3 3 0 0 0-3 3v15a4 4 0 0 1 4-2h3Z",
};
</script>
<template>
  <svg
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.55"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path :d="paths[name] ?? paths.spark" />
  </svg>
</template>
