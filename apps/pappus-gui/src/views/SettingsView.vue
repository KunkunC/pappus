<script setup lang="ts">
import { onMounted, reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { explain } from "../format";
import Icon from "../components/Icon.vue";
import { useAppStore } from "../stores/app";
import type { Settings } from "../api";

const emit = defineEmits<{ save: [settings: Settings] }>();
const store = useAppStore();
const { t } = useI18n();
const saving = ref(false);
const saved = ref(false);
const saveError = ref("");

const form = reactive({
  mode: "manual" as Settings["mode"],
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
  if (!store.settings) await store.loadSettings();
  if (store.settings) {
    Object.assign(form, store.settings, {
      customRules: store.settings.customRules.join("\n"),
    });
  }
});

watch(
  () => store.mode,
  (mode) => (form.mode = mode as Settings["mode"]),
);
watch(form, () => (saved.value = false));
async function submit() {
  if (form.mixedPort === form.pacPort) {
    saveError.value = t("ui.portError");
    return;
  }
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
    saveError.value = explain(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <form class="page" @submit.prevent="submit">
    <div class="page-head" data-tauri-drag-region>
      <h1 data-tauri-drag-region>{{ t("settings.title") }}</h1>
      <button type="submit" class="primary" :disabled="saving || store.busy">
        <Icon :name="saving ? 'refresh' : 'check'" :class="{ spin: saving }" />{{
          t(saved ? "ui.saved" : "servers.save")
        }}
      </button>
    </div>
    <p v-if="saveError" class="error" role="alert">{{ saveError }}</p>
    <div class="scroll stack">
      <section class="glass group">
        <h3><Icon name="settings" />{{ t("ui.general") }}</h3>
        <div class="setting">
          <span>{{ t("settings.theme") }}</span>
          <div class="segments" role="group" :aria-label="t('settings.theme')">
            <button
              v-for="theme in ['system', 'light', 'dark'] as const"
              :key="theme"
              type="button"
              :class="{ active: form.theme === theme }"
              :aria-pressed="form.theme === theme"
              @click="form.theme = theme"
            >
              {{ t("settings.themes." + theme) }}
            </button>
          </div>
        </div>
        <label class="setting"
          >{{ t("settings.language")
          }}<select v-model="form.language">
            <option value="zh-CN">简体中文</option>
            <option value="en">English</option>
          </select></label
        >
        <label class="setting"
          >{{ t("settings.autoRefresh")
          }}<input
            type="number"
            min="0"
            max="8760"
            v-model.number="form.subscriptionsAutoRefreshHours"
            required
        /></label>
      </section>
      <section class="glass group">
        <h3><Icon name="connection" />{{ t("ui.networkTitle") }}</h3>
        <label class="setting"
          >{{ t("settings.mode") }}
          <select v-model="form.mode">
            <option v-for="mode in ['local', 'manual', 'pac', 'global']" :key="mode" :value="mode">
              {{ t("settings.modes." + mode) }}
            </option>
          </select>
        </label>
        <label class="setting"
          >{{ t("settings.listen")
          }}<input id="listen" v-model="form.listen" required spellcheck="false"
        /></label>
        <label class="setting"
          >{{ t("settings.mixedPort")
          }}<input
            id="mixed-port"
            v-model.number="form.mixedPort"
            type="number"
            min="1"
            max="65535"
            required
        /></label>
        <label class="setting"
          >{{ t("settings.pacPort")
          }}<input
            id="pac-port"
            v-model.number="form.pacPort"
            type="number"
            min="1"
            max="65535"
            required
        /></label>
        <label class="setting"
          >{{ t("settings.udp") }}<input v-model="form.udp" type="checkbox"
        /></label>
      </section>
      <section class="glass group">
        <h3><Icon name="shield" />PAC</h3>
        <label class="setting"
          >{{ t("settings.gfwlist") }}<input v-model="form.useGfwlist" type="checkbox"
        /></label>
        <label class="rules"
          >{{ t("settings.rules") }}
          <textarea
            v-model="form.customRules"
            rows="4"
            spellcheck="false"
            placeholder="DOMAIN-SUFFIX,example.com,PROXY"
          />
        </label>
      </section>
      <section class="glass group">
        <h3><Icon name="box" />{{ t("settings.about") }}</h3>
        <label class="setting"
          >{{ t("settings.logLevel")
          }}<select v-model="form.logLevel">
            <option v-for="l of ['trace', 'debug', 'info', 'warn', 'error']" :key="l">{{ l }}</option>
          </select></label
        >
        <div class="setting">Pappus <span class="subtle">v0.2.0</span></div>
        <div class="setting">
          sing-box
          <span class="subtle">{{
            store.kernel ? store.kernel.version + " · " + store.kernel.arch : t("settings.aboutNoKernel")
          }}</span>
        </div>
      </section>
    </div>
  </form>
</template>
<style scoped>
.group {
  padding: 6px 20px 7px;
}
.group h3 {
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 11px 0;
}
.group h3 svg {
  color: var(--blue);
}
.setting,
.rules {
  display: flex;
  gap: 12px;
  align-items: center;
  justify-content: space-between;
  border-top: 1px solid var(--line);
  padding: 9px 0;
  min-height: 45px;
}
.setting input:not([type="checkbox"]),
.setting select {
  width: clamp(140px, 23vw, 220px);
}
.setting input[type="number"] {
  width: 100px;
  text-align: right;
}
.rules {
  align-items: stretch;
  flex-direction: column;
}
</style>
