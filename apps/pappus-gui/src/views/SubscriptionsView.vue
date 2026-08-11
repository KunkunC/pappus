<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useAppStore } from "../stores/app";
import SubItem from "../components/SubItem.vue";
import AddSubscriptionModal from "../components/AddSubscriptionModal.vue";

const store = useAppStore();
const { t } = useI18n();
const showModal = ref(false);
const refreshError = ref("");

onMounted(() => store.loadSubscriptions());

async function onSave(payload: { name: string; url: string }) {
  await store.addSubscription(payload.name, payload.url);
  showModal.value = false;
}

async function onRefresh(id: string) {
  refreshError.value = "";
  try {
    await store.refreshSubscription(id);
  } catch {
    refreshError.value = t("subscriptions.refreshFailed");
  }
}

async function onRemove(id: string) {
  await store.removeSubscription(id);
}
</script>

<template>
  <div>
    <div class="head">
      <h2>{{ t("subscriptions.title") }}</h2>
      <button @click="showModal = true">{{ t("subscriptions.add") }}</button>
    </div>
    <p v-if="store.subscriptions.length === 0" class="empty">
      {{ t("subscriptions.empty") }}
    </p>
    <p v-if="refreshError" class="error">{{ refreshError }}</p>
    <ul>
      <SubItem
        v-for="s in store.subscriptions"
        :key="s.id"
        :subscription="s"
        @refresh="onRefresh"
        @remove="onRemove"
      />
    </ul>
    <AddSubscriptionModal :open="showModal" @save="onSave" @close="showModal = false" />
  </div>
</template>

<style scoped>
.head { display: flex; justify-content: space-between; align-items: center; }
ul { list-style: none; padding: 0; }
.empty { color: #888; }
.error { color: #c00; font-size: 12px; }
</style>
