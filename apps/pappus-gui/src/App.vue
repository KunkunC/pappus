<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import { RouterLink, RouterView } from "vue-router";
import { useI18n } from "vue-i18n";
import { listen } from "@tauri-apps/api/event";
import { useAppStore } from "./stores/app";

const store = useAppStore();
const { t } = useI18n();
const unlisteners: Array<() => void> = [];

onMounted(() => {
  store.load();
  listen("tray-toggle-proxy", () => store.toggleProxy(!store.proxy_enabled)).then((u) =>
    unlisteners.push(u)
  );
  listen("tray-set-mode", (e) => store.setMode(String(e.payload))).then((u) =>
    unlisteners.push(u)
  );
  listen("tray-select-server", (e) => store.selectServer(String(e.payload))).then((u) =>
    unlisteners.push(u)
  );
});

onUnmounted(() => unlisteners.forEach((u) => u()));
</script>

<template>
  <div class="layout">
    <aside class="side">
      <div class="brand">Pappus</div>
      <nav class="nav">
        <RouterLink to="/servers">{{ t("nav.servers") }}</RouterLink>
        <RouterLink to="/subscriptions">{{ t("nav.subscriptions") }}</RouterLink>
        <RouterLink to="/logs">{{ t("nav.logs") }}</RouterLink>
        <RouterLink to="/settings">{{ t("nav.settings") }}</RouterLink>
      </nav>
      <div class="status">
        <label>
          <input
            type="checkbox"
            :checked="store.proxy_enabled"
            @change="store.toggleProxy(($event.target as HTMLInputElement).checked)"
          />
          {{ t("status.proxy") }} {{ store.proxy_enabled ? t("status.on") : t("status.off") }}
        </label>
        <div>{{ t("status.mode") }}: {{ store.mode }}</div>
        <div>{{ t("status.backend") }}: {{ store.backend_status }}</div>
      </div>
    </aside>
    <main class="content">
      <RouterView />
    </main>
  </div>
</template>

<style scoped>
.layout { display: flex; height: 100vh; font-family: system-ui, sans-serif; }
.side { width: 180px; border-right: 1px solid #ddd; padding: 16px; display: flex; flex-direction: column; gap: 12px; }
.nav { display: flex; flex-direction: column; gap: 8px; }
.status { margin-top: auto; font-size: 12px; color: #555; display: flex; flex-direction: column; gap: 4px; }
.content { flex: 1; padding: 16px; overflow: auto; }
</style>
