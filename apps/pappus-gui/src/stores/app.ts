import { defineStore } from "pinia";
import { api, type AppState, type Server, type Settings, type Subscription } from "../api";
import { i18n } from "../i18n";
import { applyTheme } from "../theme";

interface AppStoreState extends AppState {
  logs: string[];
  loading: boolean;
  error: string | null;
  speeds: { up: number; down: number };
  trafficPrev: { up: number; down: number; ts: number } | null;
  settings: Settings | null;
  latencyById: Record<string, number | "…" | "timeout">;
}

export const useAppStore = defineStore("app", {
  state: (): AppStoreState => ({
    servers: [],
    subscriptions: [],
    selected_server: null,
    mode: "manual",
    proxy_enabled: false,
    backend_status: "stopped",
    singbox_bin: null,
    kernel: null,
    warning: null,
    logs: [],
    loading: false,
    error: null,
    speeds: { up: 0, down: 0 },
    trafficPrev: null,
    settings: null,
    latencyById: {},
  }),
  actions: {
    async load() {
      this.loading = true;
      try {
        const state = await api.getState();
        Object.assign(this, state);
      } finally {
        this.loading = false;
      }
    },
    async loadSubscriptions() {
      try {
        this.subscriptions = await api.getSubscriptions();
      } catch {
        // Tauri unavailable (tests): keep current subscriptions.
      }
    },
    async addSubscription(name: string, url: string) {
      const saved = await api.addSubscription(name, url);
      this.subscriptions.push(saved);
    },
    async refreshSubscription(id: string) {
      await api.refreshSubscription(id);
      await this.loadSubscriptions();
    },
    async removeSubscription(id: string) {
      await api.removeSubscription(id);
      this.subscriptions = this.subscriptions.filter((s) => s.id !== id);
    },
    async addServer(server: Server) {
      const saved = await api.addServer(server);
      this.servers.push(saved);
      if (!this.selected_server) this.selected_server = saved.id;
    },
    async updateServer(server: Server) {
      await api.updateServer(server);
      const idx = this.servers.findIndex((s) => s.id === server.id);
      if (idx >= 0) this.servers[idx] = server;
    },
    async removeServer(id: string) {
      await api.removeServer(id);
      this.servers = this.servers.filter((s) => s.id !== id);
      if (this.selected_server === id) this.selected_server = null;
    },
    async selectServer(id: string) {
      await api.selectServer(id);
      this.selected_server = id;
    },
    async testLatency(id: string) {
      return api.testLatency(id);
    },
    async toggleProxy(enabled: boolean, bin?: string | null) {
      this.error = null;
      this.trafficPrev = null;
      this.speeds = { up: 0, down: 0 };
      try {
        await api.setProxyEnabled(enabled, bin ?? this.singbox_bin);
        this.proxy_enabled = enabled;
        this.backend_status = enabled ? "running" : "stopped";
      } catch (e) {
        this.error = String(e);
        throw e;
      } finally {
        await this.refreshLogs();
      }
    },
    async pollTraffic() {
      try {
        const [up, down] = await api.getTraffic();
        const now = Date.now();
        const prev = this.trafficPrev;
        if (prev) {
          const dt = Math.max((now - prev.ts) / 1000, 0.1);
          this.speeds = {
            up: Math.max(0, (up - prev.up) / dt),
            down: Math.max(0, (down - prev.down) / dt),
          };
        }
        this.trafficPrev = { up, down, ts: now };
      } catch {
        this.speeds = { up: 0, down: 0 };
      }
    },
    async refreshLogs() {
      this.logs = await api.getLogs(500);
    },
    async clearLogs() {
      await api.clearLogs();
      this.logs = [];
    },
    async setLocale(locale: string) {
      await api.setLocale(locale);
      try {
        localStorage.setItem("pappus-locale", locale);
      } catch {
        // localStorage unavailable: keep in-memory switch only.
      }
      i18n.global.locale.value = locale as "zh-CN" | "en";
    },
    async loadSettings() {
      try {
        this.settings = await api.getSettings();
        applyTheme(this.settings.theme);
      } catch {
        // Tauri unavailable (tests): keep current settings.
      }
    },
    async saveSettings(settings: Settings) {
      await api.updateSettings(settings);
      this.settings = settings;
      applyTheme(settings.theme);
      if (typeof localStorage !== "undefined") {
        localStorage.setItem("pappus-theme", settings.theme);
      }
      if (settings.mode !== this.mode) {
        await this.setMode(settings.mode);
      }
      if (settings.language !== (i18n.global.locale.value as string)) {
        await this.setLocale(settings.language);
      }
    },
    async setMode(mode: string) {
      await api.setMode(mode);
      this.mode = mode;
      await this.load();
    },
  },
});
