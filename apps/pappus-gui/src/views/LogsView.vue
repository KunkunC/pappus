<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import Confirm from "../components/Confirm.vue";
import Icon from "../components/Icon.vue";
import { useAppStore } from "../stores/app";

const store = useAppStore();
const { t } = useI18n();
const filter = ref("");
const paused = ref(false),
  confirm = ref(false),
  copied = ref(false),
  level = ref("all"),
  error = ref("");
let reset: ReturnType<typeof setTimeout>;
let timer: ReturnType<typeof setInterval> | undefined;

function clean(line: string): string {
  const formatted = formatLocalTime(line);
  return formatted
    .replace(/\u001b\[[0-9;]*m/g, "")
    .replace(/\u0000/g, "")
    .replace(/\uFFFD/g, "")
    .trim();
}

function formatLocalTime(line: string): string {
  const m = line.match(/^(\d{4}-\d{2}-\d{2}T[\d:.]+Z?)\s+/);
  if (!m) return line;
  const ts = new Date(m[1]);
  if (Number.isNaN(ts.getTime())) return line;
  const pad = (n: number) => String(n).padStart(2, "0");
  const local =
    `${ts.getFullYear()}-${pad(ts.getMonth() + 1)}-${pad(ts.getDate())} ` +
    `${pad(ts.getHours())}:${pad(ts.getMinutes())}:${pad(ts.getSeconds())}`;
  return line.replace(m[1], local);
}

function severity(line: string) {
  return line.match(/\b(ERROR|FATAL|WARN|INFO|DEBUG|TRACE)\b/i)?.[1].toUpperCase() ?? "";
}
const visible = computed(() =>
  store.logs
    .map(clean)
    .filter(
      (l) =>
        l &&
        l.toLowerCase().includes(filter.value.toLowerCase()) &&
        (level.value === "all" ||
          severity(l) === level.value ||
          (level.value === "ERROR" && severity(l) === "FATAL")),
    ),
);
async function refresh() {
  if (paused.value) return;
  try {
    await store.refreshLogs();
  } catch (e) {
    error.value = String(e);
  }
}
onMounted(() => {
  refresh();
  timer = setInterval(refresh, 2000);
});
onUnmounted(() => {
  clearInterval(timer);
  clearTimeout(reset);
});
async function copy() {
  try {
    await navigator.clipboard.writeText(visible.value.join("\n"));
    copied.value = true;
    clearTimeout(reset);
    reset = setTimeout(() => (copied.value = false), 1700);
  } catch {
    error.value = t("ui.copyFailed");
  }
}
async function clear() {
  try {
    await store.clearLogs();
  } catch (e) {
    error.value = String(e);
  }
  confirm.value = false;
}
</script>
<template>
  <div class="page">
    <div class="page-head" data-tauri-drag-region>
      <h1 data-tauri-drag-region>{{ t("logs.title") }}</h1>
      <div class="row-tools">
        <button
          @click="
            paused = !paused;
            refresh();
          "
        >
          <Icon :name="paused ? 'play' : 'pause'" />{{ t(paused ? "ui.resume" : "ui.pause") }}
        </button>
        <button :disabled="!visible.length" @click="copy">
          <Icon :name="copied ? 'check' : 'copy'" />{{ t(copied ? "ui.copied" : "logs.copy") }}
        </button>
        <button class="danger" :disabled="!store.logs.length" @click="confirm = true">
          <Icon name="trash" />{{ t("logs.clear") }}
        </button>
      </div>
    </div>
    <div class="toolbar">
      <label class="search"
        ><Icon name="search" /><input
          v-model="filter"
          type="search"
          :placeholder="t('logs.filter')"
          :aria-label="t('logs.filter')"
      /></label>
      <select v-model="level" :aria-label="t('settings.logLevel')">
        <option value="all">{{ t("ui.allLevels") }}</option>
        <option v-for="key in ['ERROR', 'WARN', 'INFO', 'DEBUG', 'TRACE']" :key="key">{{ key }}</option>
      </select>
    </div>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <section class="glass log-pane">
      <div class="between subtle">
        <span
          ><i class="dot" :class="{ online: !paused }"></i
          >{{ t(paused ? "ui.paused" : "ui.streaming") }}</span
        >{{ visible.length }} / {{ store.logs.length }}
      </div>
      <div class="scroll">
        <div v-if="!visible.length" class="empty">
          <Icon name="logs" :size="30" />{{ t(store.logs.length ? "ui.noMatches" : "ui.noLogs") }}
        </div>
        <pre v-for="(line, i) in visible" :key="i" :class="severity(line)">{{ line }}</pre>
      </div>
    </section>
    <Confirm
      v-if="confirm"
      :title="t('settings.clearLogs')"
      :message="t('ui.clearHint')"
      :action="t('logs.clear')"
      @confirm="clear"
      @close="confirm = false"
    />
  </div>
</template>
<style scoped>
.log-pane {
  min-height: 0;
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.log-pane .between {
  padding: 13px 19px;
  border-bottom: 1px solid var(--line);
}
pre {
  margin: 0;
  font:
    12px/1.55 "SF Mono",
    Menlo,
    monospace;
  padding: 8px 18px;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  user-select: text;
}
pre:nth-child(even) {
  background: var(--field);
}
.ERROR,
.FATAL {
  color: var(--red);
}
.WARN {
  color: var(--amber);
}
</style>
