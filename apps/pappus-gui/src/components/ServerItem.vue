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
  <li class="server card" :class="{ selected }">
    <span class="status-dot" :class="{ on: selected }"></span>
    <div class="info">
      <button class="select" data-test="select" @click="emit('select', server.id)">
        {{ server.name }}
      </button>
      <span class="meta">{{ server.type }} · {{ server.host }}:{{ server.port }}</span>
    </div>
    <span v-if="latency !== undefined && latency !== null" class="latency pill">
      {{ latencyText(latency) }}
    </span>
    <span class="actions">
      <button class="icon-btn" title="ping" @click="emit('test', server.id)">{{ t("servers.ping") }}</button>
      <button class="icon-btn" title="qr" @click="emit('qr', server)">QR</button>
      <button class="icon-btn" @click="emit('edit', server)">{{ t("servers.edit") }}</button>
      <button class="icon-btn danger" @click="emit('remove', server.id)">{{ t("servers.delete") }}</button>
    </span>
  </li>
</template>

<style scoped>
.card {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  background: var(--surface);
  backdrop-filter: blur(var(--blur)) saturate(1.6);
  -webkit-backdrop-filter: blur(var(--blur)) saturate(1.6);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow);
  transition: transform var(--transition), border-color var(--transition);
}
.card:hover { transform: translateY(-1px); }
.server.selected { border-color: var(--accent); }
.status-dot { width: 8px; height: 8px; border-radius: 50%; background: #98989d; flex-shrink: 0; }
.status-dot.on { background: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); }
.info { display: flex; flex-direction: column; min-width: 0; }
.select {
  text-align: left;
  font-size: 16px;
  font-weight: 500;
  padding: 7px 14px;
  border-radius: var(--radius-md);
  background: var(--surface-strong);
  backdrop-filter: blur(var(--blur)) saturate(1.5);
  -webkit-backdrop-filter: blur(var(--blur)) saturate(1.5);
  border: 1px solid var(--border);
  color: var(--text);
  transition: border-color var(--transition), box-shadow var(--transition);
}
.select:hover {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}
.meta { color: var(--text-secondary); font-size: 14px; }
.pill {
  font-size: 13px;
  padding: 3px 10px;
  border-radius: 999px;
  background: var(--bg-accent);
  color: var(--text-secondary);
  border: 1px solid var(--border);
}
.actions { margin-left: auto; display: flex; gap: 6px; }
.icon-btn {
  padding: 5px 10px;
  font-size: 14px;
  border-radius: var(--radius-sm);
  color: var(--text);
  background: var(--surface-strong);
  border: 1px solid var(--border);
  transition: background var(--transition), color var(--transition);
}
.icon-btn:hover { background: var(--accent-soft); color: var(--accent); border-color: transparent; }
.icon-btn.danger:hover { background: rgba(255, 69, 58, 0.12); color: #ff453a; }
</style>
