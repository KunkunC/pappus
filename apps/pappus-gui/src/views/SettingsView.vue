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
  };
  emit("save", settings);
  saving.value = true;
  try {
    await store.saveSettings(settings);
    saved.value = true;
    setTimeout(() => (saved.value = false), 2000);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <div>
    <h2>{{ t("settings.title") }}</h2>
    <form class="settings" @submit.prevent="submit">
      <label>
        {{ t("settings.mode") }}
        <select v-model="form.mode">
          <option value="global">{{ t("settings.modes.global") }}</option>
          <option value="pac">{{ t("settings.modes.pac") }}</option>
          <option value="manual">{{ t("settings.modes.manual") }}</option>
        </select>
      </label>
      <label>
        {{ t("settings.mixedPort") }}
        <input id="mixed-port" v-model.number="form.mixedPort" type="number" min="1" max="65535" />
      </label>
      <label>
        {{ t("settings.pacPort") }}
        <input id="pac-port" v-model.number="form.pacPort" type="number" min="1" max="65535" />
      </label>
      <label>
        {{ t("settings.listen") }}
        <input id="listen" v-model="form.listen" />
      </label>
      <label>
        <input v-model="form.udp" type="checkbox" />
        {{ t("settings.udp") }}
      </label>
      <label>
        <input v-model="form.useGfwlist" type="checkbox" />
        {{ t("settings.gfwlist") }}
      </label>
      <label>
        {{ t("settings.rules") }}
        <textarea v-model="form.customRules" rows="6" placeholder="DOMAIN-SUFFIX,example.com,PROXY" />
      </label>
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
      <label>
        {{ t("settings.theme") }}
        <select v-model="form.theme">
          <option value="system">{{ t("settings.themes.system") }}</option>
          <option value="light">{{ t("settings.themes.light") }}</option>
          <option value="dark">{{ t("settings.themes.dark") }}</option>
        </select>
      </label>
      <div class="actions">
        <button type="submit" :disabled="saving">
          {{ saving ? "…" : t("servers.save") }}
        </button>
        <span v-if="saved" class="saved">✓</span>
      </div>
    </form>
  </div>
</template>

<style scoped>
.settings { display: flex; flex-direction: column; gap: 12px; max-width: 480px; }
.settings label { display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
.settings input[type="checkbox"] { align-self: flex-start; }
.actions { display: flex; align-items: center; gap: 8px; }
.saved { color: #2a7; }
</style>
