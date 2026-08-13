<script setup lang="ts">
import { computed, onMounted, onUnmounted } from "vue";
import { RouterLink, RouterView, useRoute } from "vue-router";
import { useI18n } from "vue-i18n";
import { listen } from "@tauri-apps/api/event";
import { useAppStore } from "./stores/app";
import { watchSystemTheme } from "./theme";

const store = useAppStore();
const route = useRoute();
const { t } = useI18n();
const unlisteners: Array<() => void> = [];
let unwatchTheme: (() => void) | undefined;
let speedTimer: ReturnType<typeof setInterval> | undefined;

const navItems = [
  { path: "/servers", key: "servers" },
  { path: "/subscriptions", key: "subscriptions" },
  { path: "/connection", key: "connection" },
  { path: "/logs", key: "logs" },
  { path: "/settings", key: "settings" },
];

const activeIndex = computed(() => {
  const idx = navItems.findIndex((n) => route.path.startsWith(n.path));
  return Math.max(0, idx);
});

function fmtSpeed(bps: number): string {
  if (bps >= 1024 * 1024) return (bps / (1024 * 1024)).toFixed(1) + " MB/s";
  if (bps >= 1024) return (bps / 1024).toFixed(1) + " KB/s";
  return `${Math.round(bps)} B/s`;
}

onMounted(() => {
  store.load();
  store.loadSettings();
  speedTimer = setInterval(() => {
    if (store.proxy_enabled) {
      store.pollTraffic();
    }
  }, 1000);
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
  if (speedTimer) clearInterval(speedTimer);
  unwatchTheme?.();
  unlisteners.forEach((u) => u());
});
</script>

<template>
  <div class="app-root">
    <div class="layout">
      <aside class="side">
        <div class="brand">
          <span class="brand-dot"></span>
          Pappus
        </div>
        <nav class="nav">
          <span
            class="nav-indicator"
            :style="{ transform: `translateY(${4 + activeIndex * 50}px)` }"
          ></span>
          <RouterLink
            v-for="item in navItems"
            :key="item.key"
            :to="item.path"
            class="nav-item"
          >
            <svg
              v-if="item.key === 'servers'"
              viewBox="0 0 24 24"
              width="18"
              height="18"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <rect x="3" y="4" width="18" height="6" rx="2" />
              <rect x="3" y="14" width="18" height="6" rx="2" />
              <path d="M7 7h.01M7 17h.01" />
            </svg>
            <svg
              v-else-if="item.key === 'subscriptions'"
              viewBox="0 0 24 24"
              width="18"
              height="18"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
            >
              <path d="M8 6h13M8 12h13M8 18h13" />
              <circle cx="4" cy="6" r="1" />
              <circle cx="4" cy="12" r="1" />
              <circle cx="4" cy="18" r="1" />
            </svg>
            <svg
              v-else-if="item.key === 'connection'"
              viewBox="0 0 24 24"
              width="18"
              height="18"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
              <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
            </svg>
            <svg
              v-else-if="item.key === 'logs'"
              viewBox="0 0 24 24"
              width="18"
              height="18"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <path d="m5 7 5 5-5 5M12 17h7" />
            </svg>
            <svg
              v-else
              viewBox="0 0 24 24"
              width="18"
              height="18"
              fill="none"
              stroke="currentColor"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            >
              <circle cx="12" cy="12" r="3" />
              <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z" />
            </svg>
            <span>{{ t(`nav.${item.key}`) }}</span>
          </RouterLink>
        </nav>

        <div class="status-card">
          <p v-if="store.error" class="error-banner">{{ store.error }}</p>
          <p v-if="store.warning" class="warning-banner">{{ store.warning }}</p>
          <label class="switch-row">
            <span>{{ t("status.proxy") }}</span>
            <input
              type="checkbox"
              :checked="store.proxy_enabled"
              :disabled="store.mode === 'local'"
              @change="store.toggleProxy(($event.target as HTMLInputElement).checked)"
            />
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
        </div>
      </aside>
      <main class="content">
        <RouterView />
      </main>
    </div>
    <footer class="speed-bar">
      <span class="speed-item">
        <span class="arrow up">▲</span>
        {{ t("status.upload") }} {{ fmtSpeed(store.speeds.up) }}
      </span>
      <span class="speed-item">
        <span class="arrow down">▼</span>
        {{ t("status.download") }} {{ fmtSpeed(store.speeds.down) }}
      </span>
    </footer>
  </div>
</template>

<style scoped>
.app-root {
  display: flex;
  flex-direction: column;
  height: 100vh;
  background: var(--bg);
}
.layout {
  display: flex;
  gap: 12px;
  flex: 1;
  min-height: 0;
  padding: 12px 12px 8px;
}
.side {
  width: 224px;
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
  font-size: 18px;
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
.nav {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 4px 0;
}
.nav-indicator {
  position: absolute;
  left: 0;
  right: 0;
  height: 44px;
  border-radius: var(--radius-md);
  background: var(--accent-soft);
  transition: transform 0.24s cubic-bezier(0.4, 0, 0.2, 1);
  will-change: transform;
}
.nav-item {
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  gap: 10px;
  height: 44px;
  padding: 0 10px;
  border-radius: var(--radius-md);
  color: var(--text-secondary);
  font-size: 15px;
  transition: color var(--transition);
}
.nav-item:hover { color: var(--text); }
.nav-item.router-link-active { color: var(--accent); font-weight: 500; }
.status-card {
  margin-top: auto;
  display: flex;
  flex-direction: column;
  gap: 9px;
  padding: 12px;
  border-radius: var(--radius-md);
  background: var(--bg-accent);
  border: 1px solid var(--border);
  font-size: 14px;
}
.switch-row { display: flex; align-items: center; justify-content: space-between; }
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
.speed-bar {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 22px;
  padding: 7px 20px;
  background: var(--surface);
  backdrop-filter: blur(var(--blur)) saturate(1.8);
  -webkit-backdrop-filter: blur(var(--blur)) saturate(1.8);
  border-top: 1px solid var(--border);
  font-size: 13px;
  color: var(--text-secondary);
}
.speed-item { display: inline-flex; align-items: center; gap: 6px; }
.arrow.up { color: #30d158; font-size: 11px; }
.arrow.down { color: var(--accent); font-size: 11px; }
</style>
