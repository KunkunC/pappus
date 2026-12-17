<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute, useRouter } from "vue-router";
import { useAppStore } from "../stores/app";
import type { Server } from "../api";
import { explain } from "../format";
import ServerItem from "../components/ServerItem.vue";
import AddServerModal from "../components/AddServerModal.vue";
import QrModal from "../components/QrModal.vue";
import Confirm from "../components/Confirm.vue";
import Icon from "../components/Icon.vue";
const store = useAppStore();
const { t } = useI18n();
const route = useRoute(),
  router = useRouter();
const showModal = ref(false),
  saving = ref(false),
  error = ref("");
const qrServer = ref<Server | null>(null),
  editing = ref<Server | null>(null),
  removing = ref<Server | null>(null);
const query = ref(""),
  sort = ref("default"),
  testing = ref(false),
  progress = ref(0),
  total = ref(0);
const source = computed({
  get: () => store.groups.find((g) => g.id === route.query.source)?.id ?? "",
  set: (id) => {
    query.value = "";
    router.replace({ query: id ? { source: id } : {} });
  },
});
function latency(n: Server) {
  const v = store.latencyById[n.id];
  return typeof v === "number" ? v : Infinity;
}
const groups = computed(() =>
  store.groups
    .filter((g) => !source.value || g.id === source.value)
    .map((g) => {
      const q = query.value.toLowerCase().trim();
      const nodes = g.nodes.filter((n) =>
        [g.name, n.name, n.host, n.type].some((s) => s.toLowerCase().includes(q)),
      );
      if (sort.value === "latency") nodes.sort((a, b) => latency(a) - latency(b));
      if (sort.value === "name") nodes.sort((a, b) => a.name.localeCompare(b.name));
      return { ...g, nodes };
    })
    .filter((g) => g.nodes.length),
);
const limit = ref(80);
watch([query, source], () => (limit.value = 80));
const all = computed(() => groups.value.flatMap((g) => g.nodes));
const visible = computed(() => {
  let count = limit.value;
  return groups.value
    .map((g) => {
      const nodes = g.nodes.slice(0, count);
      count -= nodes.length;
      return { ...g, count: g.nodes.length, nodes };
    })
    .filter((g) => g.nodes.length);
});

function edit(node: Server | null = null) {
  editing.value = node;
  error.value = "";
  showModal.value = true;
}
async function onSave(node: Server) {
  if (saving.value) return;
  saving.value = true;
  error.value = "";
  try {
    if (node.id) await store.updateServer(node);
    else {
      await store.addServer(node);
      source.value = "manual";
    }
    showModal.value = false;
  } catch (e) {
    error.value = explain(e);
  } finally {
    saving.value = false;
  }
}
async function remove() {
  if (!removing.value) return;
  saving.value = true;
  try {
    await store.removeServer(removing.value.id);
    removing.value = null;
  } catch (e) {
    error.value = explain(e);
  } finally {
    saving.value = false;
  }
}
let generation = 0;
function cancelTests() {
  generation++;
  testing.value = false;
}
onUnmounted(cancelTests);
async function onTestAll() {
  if (testing.value) {
    cancelTests();
    return;
  }
  const run = ++generation;
  const nodes = all.value.slice();
  let i = 0;
  progress.value = 0;
  total.value = nodes.length;
  testing.value = true;
  async function worker() {
    while (i < nodes.length && run === generation) {
      await store.testLatency(nodes[i++].id);
      if (run === generation) progress.value++;
    }
  }
  await Promise.all(Array.from({ length: Math.min(6, total.value) }, worker));
  if (run === generation) testing.value = false;
}
</script>
<template>
  <div class="page">
    <div class="page-head" data-tauri-drag-region>
      <h1 data-tauri-drag-region>{{ t("servers.title") }}</h1>
      <div class="row-tools">
        <button
          v-if="store.count"
          :disabled="!all.length && !testing"
          :title="t('ui.tcp')"
          @click="onTestAll"
        >
          <Icon :name="testing ? 'close' : 'speed'" />{{
            testing ? t("qr.stop") + " " + progress + "/" + total : t("servers.testAll")
          }}
        </button>
        <button class="primary" @click="edit()"><Icon name="plus" />{{ t("servers.add") }}</button>
      </div>
    </div>
    <div v-if="store.count" class="toolbar">
      <label class="search"
        ><Icon name="search" /><input
          v-model="query"
          type="search"
          :aria-label="t('ui.search')"
          :placeholder="t('ui.search')"
      /></label>
      <select v-model="source" :aria-label="t('ui.source')">
        <option value="">{{ t("ui.all") }} · {{ store.count }}</option>
        <option v-for="g in store.groups" :key="g.id" :value="g.id">
          {{ g.name }} · {{ g.nodes.length }}
        </option>
      </select>
      <select v-model="sort" :aria-label="t('ui.sort')">
        <option value="default">{{ t("ui.default") }}</option>
        <option value="name">{{ t("servers.name") }}</option>
        <option value="latency">{{ t("ui.fastest") }}</option>
      </select>
    </div>
    <div class="scroll stack">
      <div v-if="!visible.length && !store.loading" class="empty glass">
        <div class="tile"><Icon :name="store.count ? 'search' : 'servers'" :size="29" /></div>
        <h2>{{ t(store.count ? "ui.noMatches" : "ui.noNodes") }}</h2>
        <p v-if="!store.count">{{ t("ui.getStarted") }}</p>
        <button v-if="store.count" @click="source = ''">{{ t("ui.reset") }}</button>
        <RouterLink v-else to="/subscriptions?add=1" class="btn primary"
          ><Icon name="subscriptions" />{{ t("subscriptions.add") }}</RouterLink
        >
      </div>
      <section v-for="group in visible" :key="group.id">
        <div class="group-title">
          <Icon :name="group.id === 'manual' ? 'servers' : 'subscriptions'" :size="16" />
          <span class="truncate">{{ group.name }}</span
          ><span>{{ group.count }}</span>
        </div>
        <ul class="glass list">
          <ServerItem
            v-for="s in group.nodes"
            :key="s.id"
            :server="s"
            :readonly="group.id !== 'manual'"
            :selected="s.id === store.selected_server"
            :latency="store.latencyById[s.id]"
            :busy="store.busy"
            @select="store.selectServer"
            @edit="edit"
            @remove="
              removing = s;
              error = '';
            "
            @test="store.testLatency"
            @qr="qrServer = $event"
          />
        </ul>
      </section>
      <button v-if="all.length > limit" @click="limit += 80">
        {{ t("ui.more") }} · {{ all.length - limit }}
      </button>
    </div>
    <AddServerModal
      v-if="showModal"
      open
      :editing="editing"
      :busy="saving"
      :error="error"
      @save="onSave"
      @close="showModal = false"
    />
    <QrModal v-if="qrServer" open :server="qrServer" @close="qrServer = null" />
    <Confirm
      v-if="removing"
      :title="t('ui.deleteNode')"
      :message="removing.name"
      :action="t('servers.delete')"
      :error="error"
      :busy="saving"
      @close="removing = null"
      @confirm="remove"
    />
  </div>
</template>
