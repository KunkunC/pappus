<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useAppStore } from "../stores/app";

const store = useAppStore();
const { t } = useI18n();
const filter = ref("");
let timer: ReturnType<typeof setInterval> | undefined;

function clean(line: string): string {
  return line
    .replace(/\u001b\[[0-9;]*m/g, "")
    .replace(/\u0000/g, "")
    .replace(/\uFFFD/g, "")
    .trim();
}

const visible = computed(() =>
  store.logs
    .map(clean)
    .filter((l) => !filter.value || l.includes(filter.value))
);

onMounted(() => {
  store.refreshLogs();
  timer = setInterval(() => store.refreshLogs(), 2000);
});

onUnmounted(() => {
  if (timer) clearInterval(timer);
});

async function copyAll() {
  await navigator.clipboard.writeText(store.logs.map(clean).filter(Boolean).join("\n"));
}
</script>

<template>
  <div class="page">
    <div class="page-head">
      <h2>{{ t("logs.title") }}</h2>
      <div class="head-actions">
        <input v-model="filter" :placeholder="t('logs.filter')" />
        <button class="btn" @click="store.clearLogs">{{ t("logs.clear") }}</button>
        <button class="btn" @click="copyAll">{{ t("logs.copy") }}</button>
      </div>
    </div>
    <pre class="logs">{{ visible.join("\n") }}</pre>
  </div>
</template>

<style scoped>
.page { display: flex; flex-direction: column; gap: 14px; }
.page-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
}
.page-head h2 { margin: 0; font-size: 22px; font-weight: 600; }
.head-actions { display: flex; gap: 8px; align-items: center; }
.head-actions input {
  padding: 7px 12px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--text);
  outline: none;
}
.head-actions input:focus { border-color: var(--accent); }
.btn {
  padding: 7px 14px;
  border-radius: var(--radius-sm);
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--text);
  transition: background var(--transition), color var(--transition);
}
.btn:hover { background: var(--accent-soft); color: var(--accent); }
.logs {
  margin: 0;
  padding: 14px 16px;
  min-height: 320px;
  overflow: auto;
  white-space: pre-wrap;
  font-family: "SF Mono", ui-monospace, Menlo, monospace;
  font-size: 13px;
  line-height: 1.55;
  color: var(--text);
  background: var(--surface);
  backdrop-filter: blur(var(--blur)) saturate(1.4);
  -webkit-backdrop-filter: blur(var(--blur)) saturate(1.4);
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow);
}
</style>
