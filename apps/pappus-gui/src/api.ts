import { invoke } from "@tauri-apps/api/core";

export interface Server {
  id: string;
  type: "trojan" | "shadowsocks" | "vless" | "vmess" | "hysteria2";
  name: string;
  host: string;
  port: number;
  password: string;
  cipher: string | null;
  sni: string | null;
  udp: boolean;
  insecure: boolean;
  uuid: string | null;
  alter_id: number | null;
  security: string | null;
  network: string | null;
  ws_path: string | null;
  ws_host: string | null;
  grpc_service_name: string | null;
  flow: string | null;
  reality_public_key: string | null;
  reality_short_id: string | null;
  obfs: string | null;
  obfs_password: string | null;
  alpn?: string[];
  fingerprint?: string | null;
}

export interface Subscription {
  id: string;
  name: string;
  url: string;
  nodes: Server[];
  skipped?: number;
  usage?: { used: number; total: number | null; expire: number | null } | null;
  updated_at: string | null;
}

export interface AppState {
  servers: Server[];
  subscriptions: Subscription[];
  selected_server: string | null;
  mode: string;
  proxy_enabled: boolean;
  backend_status: string;
  singbox_bin: string | null;
  kernel: { version: string; arch: string; source: string } | null;
  warning: string | null;
}

export interface DiagramState {
  mode: string;
  proxyEnabled: boolean;
  systemProxyConsistent: boolean | null;
  kernelRunning: boolean;
  kernelLastExit: number | null;
  server: { name: string; host: string; port: number; latencyMs: number | null } | null;
  recentErrors: string[];
}

export interface Settings {
  mode: "local" | "global" | "pac" | "manual";
  mixedPort: number;
  pacPort: number;
  listen: string;
  udp: boolean;
  useGfwlist: boolean;
  customRules: string[];
  language: string;
  logLevel: string;
  theme: "system" | "light" | "dark";
  subscriptionsAutoRefreshHours: number;
}

export const api = {
  getState: () => invoke<AppState>("get_state"),
  getSubscriptions: () => invoke<Subscription[]>("get_subscriptions"),
  addSubscription: (name: string, url: string) =>
    invoke<Subscription>("add_subscription", { name, url }),
  editSubscription: (id: string, name: string, url: string) =>
    invoke<void>("edit_subscription", { id, name, url }),
  refreshSubscription: (id: string) => invoke<number>("refresh_subscription", { id }),
  removeSubscription: (id: string) => invoke<void>("remove_subscription", { id }),
  addServer: (server: Server) => invoke<Server>("add_server", { server }),
  updateServer: (server: Server) => invoke<void>("update_server", { server }),
  removeServer: (id: string) => invoke<void>("remove_server", { id }),
  selectServer: (id: string) => invoke<void>("select_server", { id }),
  parseShareLink: (text: string) => invoke<Server>("parse_share_link", { text }),
  setProxyEnabled: (enabled: boolean, bin: string | null) =>
    invoke<void>("set_proxy_enabled", { enabled, bin }),
  getTraffic: () => invoke<[number, number]>("get_traffic"),
  getDiagramState: () => invoke<DiagramState>("get_diagram_state"),
  testLatency: (id: string) => invoke<number>("test_latency", { id }),
  generateQrcode: (serverId: string) => invoke<string>("generate_qrcode", { serverId }),
  decodeQrcodeImage: (fileBase64: string) => invoke<Server>("decode_qrcode_image", { fileBase64 }),
  captureQrcode: (frameBase64: string) => invoke<Server>("capture_qrcode", { frameBase64 }),
  getLogs: (limit: number) => invoke<string[]>("get_logs", { limit }),
  clearLogs: () => invoke<void>("clear_logs"),
  setLocale: (locale: string) => invoke<void>("set_locale", { locale }),
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (settings: Settings) => invoke<void>("update_settings", { settings }),
  setMode: (mode: string) => invoke<void>("set_mode", { mode }),
};
