<script setup lang="ts">
import { onMounted, reactive, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useAppStore } from "../stores/app";
import type { Settings } from "../api";

const emit = defineEmits<{ save: [settings: Settings] }>();
const store = useAppStore();
const { t } = useI18n();
const saving = ref(false);
const saved = ref(false);
const saveError = ref("");

const form = reactive({
  mode: "manual" as "global" | "pac" | "manual",
  mixedPort: 1080,
  pacPort: 8090,
  listen: "127.0.0.1",
  udp: true,
  useGfwlist: true,
  customRules: "",
  language: "zh-CN",
  logLevel: "info",
  theme: "system" as "system" | "light" | "dark",
  subscriptionsAutoRefreshHours: 12,
});

onMounted(async () => {
  await store.loadSettings();
  if (store.settings) {
    Object.assign(form, store.settings, {
      customRules: store.settings.customRules.join("\n"),
    });
  }
});

async function submit() {
  const settings: Settings = {
    mode: form.mode,
    mixedPort: Number(form.mixedPort),
    pacPort: Number(form.pacPort),
    listen: form.listen.trim(),
    udp: form.udp,
    useGfwlist: form.useGfwlist,
    customRules: form.customRules
      .split("\n")
      .map((s) => s.trim())
      .filter(Boolean),
    language: form.language,
    logLevel: form.logLevel,
    theme: form.theme,
    subscriptionsAutoRefreshHours: Number(form.subscriptionsAutoRefreshHours),
  };
  emit("save", settings);
  saving.value = true;
  saveError.value = "";
  try {
    await store.saveSettings(settings);
    saved.value = true;
    setTimeout(() => (saved.value = false), 2000);
  } catch (e) {
    saveError.value = String(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <div class="page">
    <div class="page-head">
      <h2>{{ t("settings.title") }}</h2>
    </div>
    <form class="settings-card" @submit.prevent="submit">
      <section class="group">
        <label>
          {{ t("settings.mode") }}
          <select v-model="form.mode">
            <option value="local">{{ t("settings.modes.local") }}</option>
            <option value="manual">{{ t("settings.modes.manual") }}</option>
            <option value="pac">{{ t("settings.modes.pac") }}</option>
            <option value="global">{{ t("settings.modes.global") }}</option>
          </select>
          <span class="mode-hint">{{ t(`settings.modeHint.${form.mode}`) }}</span>
        </label>
        <div class="row">
          <label>
            {{ t("settings.mixedPort") }}
            <input id="mixed-port" v-model.number="form.mixedPort" type="number" min="1" max="65535" />
          </label>
          <label>
            {{ t("settings.pacPort") }}
            <input id="pac-port" v-model.number="form.pacPort" type="number" min="1" max="65535" />
          </label>
        </div>
        <label>
          {{ t("settings.listen") }}
          <input id="listen" v-model="form.listen" />
        </label>
        <label class="check">
          <input v-model="form.udp" type="checkbox" />
          {{ t("settings.udp") }}
        </label>
      </section>

      <section class="group">
        <label class="check">
          <input v-model="form.useGfwlist" type="checkbox" />
          {{ t("settings.gfwlist") }}
        </label>
        <label>
          {{ t("settings.rules") }}
          <textarea v-model="form.customRules" rows="6" placeholder="DOMAIN-SUFFIX,example.com,PROXY" />
        </label>
      </section>

      <section class="group">
        <div class="row">
          <label>
            {{ t("settings.language") }}
            <select v-model="form.language">
              <option value="zh-CN">简体中文</option>
              <option value="en">English</option>
            </select>
          </label>
          <label>
            {{ t("settings.logLevel") }}
            <select v-model="form.logLevel">
              <option value="trace">trace</option>
              <option value="debug">debug</option>
              <option value="info">info</option>
              <option value="warn">warn</option>
              <option value="error">error</option>
            </select>
          </label>
        </div>
        <label>
          {{ t("settings.theme") }}
          <select v-model="form.theme">
            <option value="system">{{ t("settings.themes.system") }}</option>
            <option value="light">{{ t("settings.themes.light") }}</option>
            <option value="dark">{{ t("settings.themes.dark") }}</option>
          </select>
        </label>
      </section>

      <section class="group">
        <h3>{{ t("settings.about") }}</h3>
        <p class="about">Pappus v0.1.0</p>
        <p v-if="store.kernel" class="about">
          {{ t("settings.aboutKernel") }}: {{ store.kernel.version }}
          <span class="muted">({{ store.kernel.arch }} · {{ store.kernel.source }})</span>
        </p>
        <p v-else class="about muted">{{ t("settings.aboutNoKernel") }}</p>
      </section>

      <section class="group">
        <label>
          {{ t("settings.autoRefresh") }}
          <input
            id="auto-refresh"
            v-model.number="form.subscriptionsAutoRefreshHours"
            type="number"
            min="0"
            max="720"
          />
        </label>
      </section>

      <div class="actions">
        <button type="submit" :disabled="saving">
          {{ saving ? "…" : t("servers.save") }}
        </button>
        <span v-if="saved" class="saved">✓</span>
      </div>
      <p v-if="saveError" class="save-error">{{ saveError }}</p>
    </form>
  </div>
</template>

<style scoped>
.page { display: flex; flex-direction: column; gap: 14px; max-width: 560px; }
.page-head h2 { margin: 0; font-size: 22px; font-weight: 600; }
.settings-card {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 18px;
  background: var(--surface);
  backdrop-filter: blur(var(--blur)) saturate(1.6);
  -webkit-backdrop-filter: blur(var(--blur)) saturate(1.6);
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow);
}
.group {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--border);
}
.group:last-of-type { border-bottom: none; padding-bottom: 0; }
.group h3 { margin: 0; font-size: 15px; font-weight: 600; }
.row { display: flex; gap: 12px; }
.row label { flex: 1; }
.settings-card label {
  display: flex;
  flex-direction: column;
  gap: 5px;
  font-size: 13px;
  color: var(--text-secondary);
}
.settings-card label.check { flex-direction: row; align-items: center; gap: 8px; color: var(--text); }
.settings-card input[type="checkbox"] { accent-color: var(--accent); }
.settings-card input:not([type="checkbox"]),
.settings-card select,
.settings-card textarea {
  padding: 7px 10px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border);
  background: var(--bg-accent);
  color: var(--text);
  outline: none;
  transition: border-color var(--transition);
}
.settings-card input:focus,
.settings-card select:focus,
.settings-card textarea:focus { border-color: var(--accent); }
.mode-hint { color: var(--text-secondary); font-size: 12px; line-height: 1.4; }
.actions { display: flex; align-items: center; gap: 8px; }
.actions button {
  padding: 8px 18px;
  border-radius: var(--radius-sm);
  background: var(--accent);
  border: none;
  color: #fff;
  transition: filter var(--transition);
}
.actions button:hover { filter: brightness(1.08); }
.saved { color: #30d158; }
.save-error { margin: 0; color: #ff453a; font-size: 12px; }
.about { margin: 0; font-size: 14px; }
.muted { color: var(--text-secondary); }
</style>
