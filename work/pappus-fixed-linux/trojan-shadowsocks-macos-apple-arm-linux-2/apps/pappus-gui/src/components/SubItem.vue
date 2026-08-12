<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import type { Subscription } from "../api";

const props = defineProps<{ subscription: Subscription }>();
const emit = defineEmits<{ refresh: [id: string]; remove: [id: string] }>();
const { t } = useI18n();
const expanded = ref(false);
</script>

<template>
  <li class="sub card">
    <button class="name" @click="expanded = !expanded">
      <span class="title">{{ props.subscription.name }}</span>
      <span class="meta url">{{ props.subscription.url }}</span>
      <span class="meta">{{ t("subscriptions.nodes") }}: {{ props.subscription.nodes.length }}</span>
      <span class="meta">
        {{ t("subscriptions.updatedAt") }}:
        {{ props.subscription.updated_at ?? t("subscriptions.never") }}
      </span>
    </button>
    <span class="actions">
      <button class="refresh" @click="emit('refresh', props.subscription.id)">
        {{ t("subscriptions.refresh") }}
      </button>
      <button @click="emit('remove', props.subscription.id)">
        {{ t("subscriptions.delete") }}
      </button>
    </span>
    <ul v-if="expanded" class="nodes">
      <li v-for="(n, i) in props.subscription.nodes" :key="n.id || `${n.host}:${n.port}-${i}`">
        {{ n.name || n.host }} · {{ n.host }}:{{ n.port }}
      </li>
    </ul>
  </li>
</template>

<style scoped>
.card {
  display: flex;
  flex-wrap: wrap;
  gap: 10px 12px;
  align-items: center;
  padding: 14px;
  background: var(--surface);
  backdrop-filter: blur(var(--blur)) saturate(1.6);
  -webkit-backdrop-filter: blur(var(--blur)) saturate(1.6);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow);
}
.name { display: flex; flex-direction: column; gap: 2px; border: 0; background: none; text-align: left; cursor: pointer; }
.title { font-size: 15px; font-weight: 600; }
.url { max-width: 420px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.meta { color: var(--text-secondary); font-size: 13px; }
.actions { margin-left: auto; display: flex; gap: 6px; }
.actions button, .refresh {
  padding: 5px 10px;
  font-size: 13px;
  border-radius: var(--radius-sm);
  color: var(--text-secondary);
  transition: background var(--transition), color var(--transition);
}
.actions button:hover, .refresh:hover { background: var(--accent-soft); color: var(--accent); }
.nodes {
  width: 100%;
  list-style: none;
  padding: 10px 0 0 12px;
  margin: 0;
  color: var(--text-secondary);
  font-size: 13px;
  border-top: 1px solid var(--border);
}
</style>
