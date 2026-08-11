import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";
import { useAppStore } from "../../stores/app";

describe("app store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.mocked(invoke).mockReset();
  });

  it("load() 填充服务器与状态", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({
      servers: [
        {
          id: "1",
          type: "trojan",
          name: "demo",
          host: "h",
          port: 443,
          password: "p",
          cipher: null,
          sni: null,
          udp: true,
          insecure: false,
        },
      ],
      subscriptions: [],
      selected_server: "1",
      mode: "manual",
      proxy_enabled: false,
      backend_status: "stopped",
      singbox_bin: null,
    });
    const store = useAppStore();
    await store.load();
    expect(store.servers).toHaveLength(1);
    expect(store.mode).toBe("manual");
    expect(invoke).toHaveBeenCalledWith("get_state");
  });

  it("toggleProxy 调用 set_proxy_enabled", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined);
    const store = useAppStore();
    await store.toggleProxy(true, "/bin/sing-box");
    expect(invoke).toHaveBeenCalledWith("set_proxy_enabled", {
      enabled: true,
      bin: "/bin/sing-box",
    });
  });
});
