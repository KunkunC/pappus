<script setup lang="ts">
import { useI18n } from "vue-i18n";
import type { Server } from "../api";

const { t } = useI18n();

defineProps<{
  server: Server;
  selected: boolean;
  latency?: number | string;
}>();
const emit = defineEmits<{
  select: [id: string];
  edit: [server: Server];
  remove: [id: string];
  test: [id: string];
  qr: [server: Server];
}>();

function latencyText(latency: number | string): string {
  if (latency === "timeout") return t("servers.timeout");
  if (latency === "…") return "…";
  return `${latency}ms`;
}
</script>

<template>
  <li class="server" :class="{ selected }">
    <button class="select" data-test="select" @click="emit('select', server.id)">
      {{ server.name }}
    </button>
    <span class="meta">{{ server.type }} · {{ server.host }}:{{ server.port }}</span>
    <span v-if="latency !== undefined && latency !== null" class="latency">
      {{ latencyText(latency) }}
    </span>
    <span class="actions">
      <button @click="emit('test', server.id)">{{ t("servers.ping") }}</button>
      <button class="qr" @click="emit('qr', server)">QR</button>
      <button @click="emit('edit', server)">{{ t("servers.edit") }}</button>
      <button @click="emit('remove', server.id)">{{ t("servers.delete") }}</button>
    </span>
  </li>
</template>

<style scoped>
.server { display: flex; gap: 12px; align-items: center; padding: 8px; border-bottom: 1px solid #eee; }
.server.selected { background: #eef6ff; }
.meta { color: #666; font-size: 12px; }
.latency { color: #2a7; font-size: 12px; }
.actions { margin-left: auto; display: flex; gap: 6px; }
</style>
