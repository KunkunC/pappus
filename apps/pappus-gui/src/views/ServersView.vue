<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useAppStore } from "../stores/app";
import type { Server } from "../api";
import ServerItem from "../components/ServerItem.vue";
import AddServerModal from "../components/AddServerModal.vue";

const store = useAppStore();
const { t } = useI18n();
const showModal = ref(false);
const editing = ref<Server | null>(null);
const latency = ref<Record<string, number | "…" | "timeout">>({});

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
  latency.value[id] = "…";
  try {
    latency.value[id] = (await store.testLatency(id)) ?? 0;
  } catch {
    latency.value[id] = "timeout";
  }
}
</script>

<template>
  <div>
    <div class="head">
      <h2>{{ t("servers.title") }}</h2>
      <button @click="openAdd">{{ t("servers.add") }}</button>
    </div>
    <ul>
      <ServerItem
        v-for="s in store.servers"
        :key="s.id"
        :server="s"
        :selected="s.id === store.selected_server"
        :latency="latency[s.id]"
        @select="store.selectServer"
        @edit="openEdit"
        @remove="store.removeServer"
        @test="onTest"
      />
    </ul>
    <AddServerModal :open="showModal" :editing="editing" @save="onSave" @close="showModal = false" />
  </div>
</template>

<style scoped>
.head { display: flex; justify-content: space-between; align-items: center; }
ul { list-style: none; padding: 0; }
</style>
