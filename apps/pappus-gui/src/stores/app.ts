import { defineStore } from "pinia";
import { api, type AppState, type Server, type Settings } from "../api";
import { i18n } from "../i18n";
import { applyTheme } from "../theme";
import { explain } from "../format";

interface AppStoreState extends AppState {
  logs: string[];
  loading: boolean;
  busy: boolean;
  error: string | null;
  speeds: { up: number; down: number };
  history: { up: number; down: number }[];
  polling: boolean;
  settings: Settings | null;
  latencyById: Record<string, number | "…" | "timeout">;
}

function appearance(settings: Settings) {
  applyTheme(settings.theme);
  i18n.global.locale.value = settings.language === "en" ? "en" : "zh-CN";
  try {
    localStorage.setItem("pappus-locale", settings.language);
    localStorage.setItem("pappus-theme", settings.theme);
  } catch {
    /* session-only preferences */
  }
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
    busy: false,
    error: null,
    speeds: { up: 0, down: 0 },
    history: [],
    polling: false,
    settings: null,
    latencyById: {},
  }),
  getters: {
    groups: (state) => [
      { id: "manual", name: i18n.global.t("ui.manualGroup"), nodes: state.servers },
      ...state.subscriptions.map(({ id, name, nodes }) => ({ id, name, nodes })),
    ],
    count(): number {
      return this.groups.reduce((n, g) => n + g.nodes.length, 0);
    },
    current(): Server | undefined {
      for (const group of this.groups) {
        const current = group.nodes.find((n) => n.id === this.selected_server);
        if (current) return current;
      }
    },
  },
  actions: {
    async load() {
      this.loading = true;
      try {
        const state = await api.getState();
        if (!state) return;
        if (state.selected_server !== this.selected_server || !state.proxy_enabled) {
          this.history = [];
          this.speeds = { up: 0, down: 0 };
        }
        Object.assign(this, state);
        if (this.settings) this.settings.mode = state.mode as Settings["mode"];
        this.error = null;
      } catch (e) {
        this.error = explain(e);
      } finally {
        this.loading = false;
      }
    },
    async addSubscription(name: string, url: string) {
      const sub = await api.addSubscription(name, url);
      await this.load();
      return sub.id;
    },
    async editSubscription(id: string, name: string, url: string) {
      await api.editSubscription(id, name, url);
      await this.load();
      this.latencyById = {};
    },
    async refreshSubscription(id: string) {
      await api.refreshSubscription(id);
      await this.load();
      this.latencyById = {};
    },
    async removeSubscription(id: string) {
      await api.removeSubscription(id);
      await this.load();
    },
    async addServer(server: Server) {
      await api.addServer(server);
      await this.load();
    },
    async updateServer(server: Server) {
      await api.updateServer(server);
      delete this.latencyById[server.id];
      await this.load();
    },
    async removeServer(id: string) {
      await api.removeServer(id);
      await this.load();
    },
    async control(action: () => Promise<unknown>) {
      if (this.busy) return;
      this.busy = true;
      try {
        await action();
        await this.load();
      } catch (e) {
        await this.load();
        this.error = explain(e);
      } finally {
        this.busy = false;
      }
    },
    async selectServer(id: string) {
      await this.control(() => api.selectServer(id));
    },
    async testLatency(id: string) {
      if (this.latencyById[id] === "…") return;
      this.latencyById[id] = "…";
      try {
        this.latencyById[id] = await api.testLatency(id);
      } catch {
        this.latencyById[id] = "timeout";
      }
    },
    async toggleProxy(enabled: boolean, bin?: string | null) {
      await this.control(async () => {
        if (enabled && this.mode === "local") await api.setMode("manual");
        await api.setProxyEnabled(enabled, bin ?? this.singbox_bin);
      });
    },
    async pollTraffic() {
      if (this.polling || !this.proxy_enabled) return;
      this.polling = true;
      const id = this.selected_server;
      try {
        const [up, down] = await api.getTraffic();
        if (!this.proxy_enabled || id !== this.selected_server) return;
        this.speeds = { up, down };
        this.history.push({ up, down });
        if (this.history.length > 60) this.history.shift();
      } catch {
        this.speeds = { up: 0, down: 0 };
      } finally {
        this.polling = false;
      }
    },
    async refreshLogs() {
      this.logs = await api.getLogs(500);
    },
    async clearLogs() {
      await api.clearLogs();
      this.logs = [];
    },
    async loadSettings() {
      try {
        const settings = await api.getSettings();
        if (settings?.theme) {
          this.settings = settings;
          appearance(settings);
        }
      } catch (e) {
        this.error = explain(e);
      }
    },
    async saveSettings(settings: Settings) {
      await api.updateSettings(settings);
      this.settings = settings;
      appearance(settings);
      await this.load();
    },
    async setMode(mode: string) {
      if (mode !== this.mode) await this.control(() => api.setMode(mode));
    },
  },
});
