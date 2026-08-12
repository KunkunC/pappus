<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useAppStore } from "../stores/app";
import type { Server } from "../api";
import ServerItem from "../components/ServerItem.vue";
import AddServerModal from "../components/AddServerModal.vue";
import QrModal from "../components/QrModal.vue";

const store = useAppStore();
const { t } = useI18n();
const showModal = ref(false);
const qrServer = ref<Server | null>(null);
const editing = ref<Server | null>(null);

onMounted(() => store.load());

async function onSave(server: Server) {
  if (server.id) {
    await store.updateServer(server);
  } else {
    await store.addServer(server);
  }
  showModal.value = false;
  editing.value = null;
}

function openAdd() {
  editing.value = null;
  showModal.value = true;
}

function openEdit(server: Server) {
  editing.value = server;
  showModal.value = true;
}

async function onTest(id: string) {
  store.latencyById[id] = "…";
  try {
    store.latencyById[id] = (await store.testLatency(id)) ?? 0;
  } catch {
    store.latencyById[id] = "timeout";
  }
}

async function onTestAll() {
  for (const s of store.servers) {
    await onTest(s.id);
  }
}

async function onQrImport(server: Server) {
  qrServer.value = null;
  await store.addServer(server);
}
</script>

<template>
  <div class="page">
    <div class="page-head">
      <h2>{{ t("servers.title") }}</h2>
      <div class="head-actions">
        <button class="btn" @click="onTestAll">{{ t("servers.testAll") }}</button>
        <button class="btn primary" @click="openAdd">{{ t("servers.add") }}</button>
      </div>
    </div>
    <ul class="servers">
      <ServerItem
        v-for="s in store.servers"
        :key="s.id"
        :server="s"
        :selected="s.id === store.selected_server"
        :latency="store.latencyById[s.id]"
        @select="store.selectServer"
        @edit="openEdit"
        @remove="store.removeServer"
        @test="onTest"
        @qr="qrServer = $event"
      />
    </ul>
    <AddServerModal :open="showModal" :editing="editing" @save="onSave" @close="showModal = false" />
    <QrModal :open="qrServer !== null" :server="qrServer" @close="qrServer = null" @imported="onQrImport" />
  </div>
</template>

<style scoped>
.page { display: flex; flex-direction: column; gap: 14px; }
.page-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.page-head h2 { margin: 0; font-size: 22px; font-weight: 600; }
.head-actions { display: flex; gap: 8px; }
.btn {
  padding: 7px 14px;
  border-radius: var(--radius-sm);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--text);
  transition: background var(--transition), color var(--transition);
}
.btn:hover { background: var(--accent-soft); color: var(--accent); }
.btn.primary { background: var(--accent); border-color: transparent; color: #fff; }
.btn.primary:hover { filter: brightness(1.08); color: #fff; }
.servers {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
</style>
