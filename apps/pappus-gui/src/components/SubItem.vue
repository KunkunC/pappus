<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { bytes, date } from "../format";
import Icon from "./Icon.vue";
import ServerItem from "./ServerItem.vue";
import { useAppStore } from "../stores/app";
import type { Subscription, Server } from "../api";
const props = defineProps<{ subscription: Subscription; refreshing?: boolean; message?: string }>();
const emit = defineEmits<{
  edit: [];
  refresh: [id: string];
  remove: [id: string];
  qr: [server: Server];
}>();
const { t } = useI18n();
const store = useAppStore();
const expanded = ref(false);
const sub = computed(() => props.subscription);
const usage = computed(() => sub.value.usage);
const current = computed(() => sub.value.nodes.find((n) => n.id === store.selected_server));
const host = computed(() => {
  try {
    return new URL(sub.value.url).hostname;
  } catch {
    return sub.value.url.split(/[/?#]/)[0];
  }
});
</script>
<template>
  <li class="sub glass">
    <div class="sub-head">
      <button class="name" :aria-expanded="expanded" @click="expanded = !expanded">
        <span class="tile"><Icon name="subscriptions" :size="22" /></span>
        <span class="details">
          <b class="truncate">{{ sub.name }}</b>
          <small class="truncate">{{ host }} · {{ t("subscriptions.nodes", sub.nodes.length) }}</small>
        </span>
        <Icon name="chevron" :class="{ rotated: expanded }" />
      </button>
      <div class="row-tools">
        <button class="refresh" :disabled="refreshing" @click="emit('refresh', sub.id)">
          <Icon name="refresh" :class="{ spin: refreshing }" />{{ t("subscriptions.refresh") }}
        </button>
        <button
          class="icon"
          :disabled="refreshing"
          :title="t('servers.edit')"
          :aria-label="t('servers.edit')"
          @click="emit('edit')"
        >
          <Icon name="edit" />
        </button>
        <button
          class="icon danger"
          :disabled="refreshing"
          :title="t('servers.delete')"
          :aria-label="t('servers.delete')"
          @click="emit('remove', sub.id)"
        >
          <Icon name="trash" />
        </button>
      </div>
    </div>
    <div class="sub-meta">
      <small
        ><Icon name="clock" :size="14" />{{ t("subscriptions.updatedAt") }}
        {{ sub.updated_at ? date(sub.updated_at) : t("subscriptions.never") }}</small
      >
      <small v-if="sub.skipped">{{ t("ui.skipped", { n: sub.skipped }) }}</small>
      <small v-if="current" class="accent truncate">{{ t("ui.selected") }} · {{ current.name }}</small>
    </div>
    <div class="quota" v-if="usage">
      <div class="between">
        <span
          >{{ bytes(usage.used)
          }}<template v-if="usage.total"> / {{ bytes(usage.total) }}</template></span
        >
        <span v-if="usage.expire">{{ t("ui.expiry") }} {{ date(usage.expire, false) }}</span>
      </div>
      <progress v-if="usage.total" :value="usage.used" :max="usage.total" />
    </div>
    <p v-if="message" role="status" class="hint">{{ message }}</p>
    <div v-if="expanded" class="nodes">
      <div class="between">
        <h3>{{ t("nav.servers") }}</h3>
        <button class="text" @click="$router.push({ path: '/servers', query: { source: sub.id } })">
          {{ t("ui.browse") }}<Icon name="chevron" :size="13" />
        </button>
      </div>
      <ul>
        <ServerItem
          v-for="s in sub.nodes.slice(0, 8)"
          :key="s.id"
          :server="s"
          readonly
          :busy="store.busy"
          :selected="s.id === store.selected_server"
          :latency="store.latencyById[s.id]"
          @qr="emit('qr', $event)"
          @test="store.testLatency"
          @select="store.selectServer"
        />
      </ul>
      <p class="hint" v-if="!sub.nodes.length">{{ t("ui.refreshFirst") }}</p>
    </div>
  </li>
</template>
<style scoped>
.sub {
  padding: 18px 20px;
}
.sub-head,
.sub-meta,
.sub-meta small {
  display: flex;
  gap: 12px;
  align-items: center;
  flex-wrap: wrap;
}
.name {
  padding: 0;
  gap: 12px;
  box-shadow: none;
  border: 0;
  background: none;
  text-align: left;
  justify-content: flex-start;
  min-width: 0;
  max-width: 100%;
  flex: 1 1 200px;
}
.name:hover {
  background: none;
  color: var(--blue);
}
.name .tile {
  height: 42px;
  width: 42px;
  border-radius: 13px;
  flex-shrink: 0;
}
.details {
  display: grid;
  gap: 3px;
  min-width: 0;
}
.details b {
  font-size: 16px;
}
.rotated {
  transform: rotate(90deg);
}
.sub-meta {
  margin-top: 16px;
}
.sub-meta small {
  gap: 5px;
}
.sub-meta .truncate {
  display: block;
  max-width: 100%;
}
.quota {
  margin-top: 15px;
  font-size: 12px;
  color: var(--muted);
}
progress {
  display: block;
  width: 100%;
  height: 7px;
  margin-top: 7px;
  accent-color: var(--blue);
}
.nodes {
  border-top: 1px solid var(--line);
  margin-top: 15px;
  padding-top: 8px;
}
.nodes .between {
  margin: 0 0 5px 5px;
}
.hint {
  margin-top: 12px;
}
</style>
