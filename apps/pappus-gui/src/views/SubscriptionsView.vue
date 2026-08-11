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
  <div class="page">
    <div class="page-head">
      <h2>{{ t("subscriptions.title") }}</h2>
      <button class="btn primary" @click="showModal = true">{{ t("subscriptions.add") }}</button>
    </div>
    <p v-if="store.subscriptions.length === 0" class="empty">{{ t("subscriptions.empty") }}</p>
    <p v-if="refreshError" class="error">{{ refreshError }}</p>
    <ul class="subs">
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
.page { display: flex; flex-direction: column; gap: 14px; }
.page-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.page-head h2 { margin: 0; font-size: 22px; font-weight: 600; }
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
.subs {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.empty { color: var(--text-secondary); }
.error { color: #ff453a; font-size: 13px; }
</style>
