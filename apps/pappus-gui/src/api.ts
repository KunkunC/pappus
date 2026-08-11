import { invoke } from "@tauri-apps/api/core";

export interface Server {
  id: string;
  type: "trojan" | "shadowsocks";
  name: string;
  host: string;
  port: number;
  password: string;
  cipher: string | null;
  sni: string | null;
  udp: boolean;
}

export interface AppState {
  servers: Server[];
  selected_server: string | null;
  mode: string;
  proxy_enabled: boolean;
  backend_status: string;
  singbox_bin: string | null;
}

export interface Settings {
  mode: "global" | "pac" | "manual";
  mixedPort: number;
  pacPort: number;
  listen: string;
  udp: boolean;
  useGfwlist: boolean;
  customRules: string[];
  language: string;
  logLevel: string;
}

export const api = {
  getState: () => invoke<AppState>("get_state"),
  addServer: (server: Server) => invoke<Server>("add_server", { server }),
  updateServer: (server: Server) => invoke<void>("update_server", { server }),
  removeServer: (id: string) => invoke<void>("remove_server", { id }),
  selectServer: (id: string) => invoke<void>("select_server", { id }),
  setProxyEnabled: (enabled: boolean, bin: string | null) =>
    invoke<void>("set_proxy_enabled", { enabled, bin }),
  testLatency: (id: string) => invoke<number>("test_latency", { id }),
  getLogs: (limit: number) => invoke<string[]>("get_logs", { limit }),
  clearLogs: () => invoke<void>("clear_logs"),
  setLocale: (locale: string) => invoke<void>("set_locale", { locale }),
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (settings: Settings) => invoke<void>("update_settings", { settings }),
  setMode: (mode: string) => invoke<void>("set_mode", { mode }),
};
