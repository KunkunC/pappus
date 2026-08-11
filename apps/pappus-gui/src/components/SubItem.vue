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
  <li class="sub">
    <button class="name" @click="expanded = !expanded">
      <span class="title">{{ props.subscription.name }}</span>
      <span class="meta">{{ props.subscription.url }}</span>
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
.sub { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; padding: 8px; border-bottom: 1px solid #eee; }
.name { display: flex; flex-direction: column; gap: 2px; border: 0; background: none; text-align: left; cursor: pointer; }
.title { font-weight: 600; }
.meta { color: #666; font-size: 12px; }
.actions { margin-left: auto; display: flex; gap: 6px; }
.nodes { width: 100%; list-style: none; padding: 4px 0 0 12px; color: #555; font-size: 12px; }
</style>
