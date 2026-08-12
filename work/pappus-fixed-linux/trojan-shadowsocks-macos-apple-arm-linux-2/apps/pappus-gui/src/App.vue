<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import { RouterLink, RouterView } from "vue-router";
import { useI18n } from "vue-i18n";
import { listen } from "@tauri-apps/api/event";
import { useAppStore } from "./stores/app";
import { watchSystemTheme } from "./theme";

const store = useAppStore();
const { t } = useI18n();
const unlisteners: Array<() => void> = [];
let unwatchTheme: (() => void) | undefined;

onMounted(() => {
  store.load();
  store.loadSettings();
  listen("tray-toggle-proxy", async () => {
    const enable = !store.proxy_enabled;
    if (enable && store.mode === "local") {
      await store.setMode("manual");
    }
    await store.toggleProxy(enable);
  }).then((u) => unlisteners.push(u));
  listen("tray-set-mode", (e) => store.setMode(String(e.payload))).then((u) =>
    unlisteners.push(u)
  );
  listen("tray-select-server", (e) => store.selectServer(String(e.payload))).then((u) =>
    unlisteners.push(u)
  );
  unwatchTheme = watchSystemTheme(store.settings?.theme ?? "system", () => {});
});

onUnmounted(() => {
  unwatchTheme?.();
  unlisteners.forEach((u) => u());
});
</script>

<template>
  <div class="layout">
    <aside class="side">
      <div class="brand">
        <span class="brand-dot"></span>
        Pappus
      </div>
      <nav class="nav">
        <RouterLink to="/servers" class="nav-item">
          <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="4" width="18" height="6" rx="2" />
            <rect x="3" y="14" width="18" height="6" rx="2" />
            <path d="M7 7h.01M7 17h.01" />
          </svg>
          <span>{{ t("nav.servers") }}</span>
        </RouterLink>
        <RouterLink to="/subscriptions" class="nav-item">
          <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
            <path d="M8 6h13M8 12h13M8 18h13" />
            <circle cx="4" cy="6" r="1" />
            <circle cx="4" cy="12" r="1" />
            <circle cx="4" cy="18" r="1" />
          </svg>
          <span>{{ t("nav.subscriptions") }}</span>
        </RouterLink>
        <RouterLink to="/logs" class="nav-item">
          <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="m5 7 5 5-5 5M12 17h7" />
          </svg>
          <span>{{ t("nav.logs") }}</span>
        </RouterLink>
        <RouterLink to="/settings" class="nav-item">
          <svg viewBox="0 0 24 24" width="17" height="17" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z" />
          </svg>
          <span>{{ t("nav.settings") }}</span>
        </RouterLink>
      </nav>

      <div class="status-card">
        <p v-if="store.error" class="error-banner">{{ store.error }}</p>
        <p v-if="store.warning" class="warning-banner">{{ store.warning }}</p>
        <label class="switch-row">
          <span>{{ t("status.proxy") }}</span>
          <span class="switch">
            <input
              type="checkbox"
              :checked="store.proxy_enabled"
              :disabled="store.mode === 'local'"
              @change="store.toggleProxy(($event.target as HTMLInputElement).checked)"
            />
            <span class="track"></span>
          </span>
        </label>
        <div class="status-line">
          <span class="dot" :class="store.proxy_enabled ? 'on' : 'off'"></span>
          {{ store.proxy_enabled ? t("status.on") : t("status.off") }}
        </div>
        <div class="status-line muted">
          {{ t("status.mode") }}: {{ t(`settings.modes.${store.mode}`) }}
        </div>
        <div v-if="store.mode === 'manual'" class="status-line muted">
          {{ t("status.localOnly") }} · 127.0.0.1:{{ store.settings?.mixedPort ?? 1080 }}
        </div>
        <div v-if="store.mode === 'local'" class="status-line muted">
          {{ t("settings.modeHint.local") }}
        </div>
        <div class="status-line muted">{{ t("status.backend") }}: {{ store.backend_status }}</div>
      </div>
    </aside>
    <main class="content">
      <RouterView />
    </main>
  </div>
</template>

<style scoped>
.layout {
  display: flex;
  gap: 12px;
  height: 100vh;
  padding: 12px;
  background: var(--bg);
}
.side {
  width: 220px;
  display: flex;
  flex-direction: column;
  gap: 18px;
  padding: 16px 12px;
  background: var(--surface);
  backdrop-filter: blur(var(--blur)) saturate(1.8);
  -webkit-backdrop-filter: blur(var(--blur)) saturate(1.8);
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow);
}
.brand {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 17px;
  font-weight: 600;
  padding: 4px 8px;
}
.brand-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}
.nav { display: flex; flex-direction: column; gap: 4px; }
.nav-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 10px;
  border-radius: var(--radius-md);
  color: var(--text-secondary);
  font-size: 14px;
  transition: background var(--transition), color var(--transition);
}
.nav-item:hover { background: var(--accent-soft); color: var(--text); }
.nav-item.router-link-active {
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 500;
}
.status-card {
  margin-top: auto;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px;
  border-radius: var(--radius-md);
  background: var(--bg-accent);
  border: 1px solid var(--border);
  font-size: 13px;
}
.switch-row { display: flex; align-items: center; justify-content: space-between; }
.switch { position: relative; display: inline-flex; }
.switch input { position: absolute; opacity: 0; inset: 0; margin: 0; cursor: pointer; }
.switch .track {
  width: 38px;
  height: 22px;
  border-radius: 11px;
  background: rgba(120, 120, 128, 0.32);
  position: relative;
  transition: background var(--transition);
}
.switch .track::after {
  content: "";
  position: absolute;
  top: 2px;
  left: 2px;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: #fff;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.25);
  transition: transform var(--transition);
}
.switch input:checked + .track { background: var(--accent); }
.switch input:checked + .track::after { transform: translateX(16px); }
.status-line { display: flex; align-items: center; gap: 6px; color: var(--text); }
.status-line.muted { color: var(--text-secondary); }
.dot { width: 8px; height: 8px; border-radius: 50%; }
.dot.on { background: #30d158; }
.dot.off { background: #98989d; }
.error-banner {
  margin: 0;
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  background: rgba(255, 69, 58, 0.14);
  color: #ff453a;
  font-size: 12px;
  word-break: break-word;
}
.warning-banner {
  margin: 0;
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  background: rgba(255, 204, 0, 0.16);
  color: #d9a400;
  font-size: 12px;
  word-break: break-word;
}
.content { flex: 1; overflow: auto; padding: 8px 16px 24px; }
</style>
