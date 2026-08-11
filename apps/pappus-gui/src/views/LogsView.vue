<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useAppStore } from "../stores/app";

const store = useAppStore();
const { t } = useI18n();
const filter = ref("");
let timer: ReturnType<typeof setInterval> | undefined;

const visible = computed(() =>
  store.logs.filter((l) => !filter.value || l.includes(filter.value))
);

onMounted(() => {
  store.refreshLogs();
  timer = setInterval(() => store.refreshLogs(), 2000);
});

onUnmounted(() => {
  if (timer) clearInterval(timer);
});

async function copyAll() {
  await navigator.clipboard.writeText(store.logs.join("\n"));
}
</script>

<template>
  <div>
    <div class="head">
      <h2>{{ t("logs.title") }}</h2>
      <input v-model="filter" :placeholder="t('logs.filter')" />
      <button @click="store.clearLogs">{{ t("logs.clear") }}</button>
      <button @click="copyAll">{{ t("logs.copy") }}</button>
    </div>
    <pre class="logs">{{ visible.join("\n") }}</pre>
  </div>
</template>

<style scoped>
.head { display: flex; gap: 8px; align-items: center; }
.logs { background: #111; color: #9f9; padding: 12px; min-height: 300px; overflow: auto; white-space: pre-wrap; }
</style>
