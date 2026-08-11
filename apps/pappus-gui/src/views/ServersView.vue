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
  <div>
    <div class="head">
      <h2>{{ t("servers.title") }}</h2>
      <div class="head-actions">
        <button class="test-all" @click="onTestAll">{{ t("servers.testAll") }}</button>
        <button @click="openAdd">{{ t("servers.add") }}</button>
      </div>
    </div>
    <ul>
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
.head { display: flex; justify-content: space-between; align-items: center; }
.head-actions { display: flex; gap: 8px; }
ul { list-style: none; padding: 0; }
</style>
