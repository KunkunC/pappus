<script setup lang="ts">
import { onMounted, onUnmounted, watch } from "vue";
import { RouterLink, RouterView, useRoute } from "vue-router";
import { useI18n } from "vue-i18n";
import { listen } from "@tauri-apps/api/event";
import { useAppStore } from "./stores/app";
import { watchSystemTheme } from "./theme";
import Icon from "./components/Icon.vue";
import { bytes } from "./format";
const mac = navigator.platform.startsWith("Mac");
const store = useAppStore();
const route = useRoute();
const { t } = useI18n();
const nav = ["connection", "servers", "subscriptions", "logs", "settings"];
const off: Array<() => void> = [];
let timer: ReturnType<typeof setInterval>;
watch(
  () => store.settings?.theme ?? "system",
  (theme, _, cleanup) => cleanup(watchSystemTheme(theme, () => {})),
  { immediate: true },
);
onMounted(() => {
  store.load();
  store.loadSettings();
  timer = setInterval(() => store.pollTraffic(), 1000);
  for (const task of [
    listen("tray-toggle-proxy", () => store.toggleProxy(!store.proxy_enabled)),
    listen("tray-set-mode", (e) => store.setMode(String(e.payload))),
    listen("tray-select-server", (e) => store.selectServer(String(e.payload))),
    listen("pappus-state", () => store.load()),
  ])
    task.then((fn) => off.push(fn)).catch(() => {});
});
onUnmounted(() => {
  clearInterval(timer);
  off.forEach((fn) => fn());
});
</script>
<template>
  <div class="layout">
    <aside :class="{ mac }" data-tauri-drag-region>
      <div class="brand" data-tauri-drag-region><span class="mark"></span>Pappus</div>
      <nav>
        <RouterLink v-for="key in nav" :key="key" :to="'/' + key">
          <Icon :name="key" :size="19" />{{ t("nav." + key) }}
          <small v-if="key === 'servers' && store.count">{{ store.count }}</small>
        </RouterLink>
      </nav>
      <div class="spacer" data-tauri-drag-region></div>
      <div class="side-speeds" v-if="route.path !== '/connection' && store.proxy_enabled">
        <span v-for="k of ['down', 'up'] as const" :key="k"
          ><Icon :name="k" :size="14" />{{ bytes(store.speeds[k]) }}/s</span
        >
      </div>
      <div class="status-card glass">
        <div class="between">
          <b
            ><i class="dot" :class="{ online: store.proxy_enabled }"></i
            >{{ t(store.proxy_enabled ? "ui.on" : "ui.off") }}</b
          >
          <button
            role="switch"
            :aria-checked="store.proxy_enabled"
            :aria-label="t('status.proxy')"
            :disabled="store.busy || (!store.current && !store.proxy_enabled)"
            @click="store.toggleProxy(!store.proxy_enabled)"
          >
            <span />
          </button>
        </div>
        <RouterLink to="/servers" class="side-node truncate" :title="store.current?.name">{{
          store.current?.name || t("ui.choose")
        }}</RouterLink>
        <div class="subtle">
          {{ t("settings.modes." + store.mode)
          }}<template v-if="store.mode !== 'local'"> · {{ store.settings?.mixedPort }}</template>
        </div>
      </div>
    </aside>
    <main>
      <div v-if="store.error || store.warning" class="alert between" role="alert">
        {{ store.error || store.warning }}
        <button
          class="icon"
          :aria-label="t('qr.close')"
          @click="store.error ? (store.error = null) : (store.warning = null)"
        >
          <Icon name="close" />
        </button>
      </div>
      <RouterView />
    </main>
  </div>
</template>
