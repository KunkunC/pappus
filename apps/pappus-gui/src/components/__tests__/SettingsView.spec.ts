import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

import { invoke } from "@tauri-apps/api/core";
import SettingsView from "../../views/SettingsView.vue";
import { useAppStore } from "../../stores/app";
import { i18n } from "../../i18n";

describe("SettingsView", () => {
  it("渲染设置项并保存", async () => {
    setActivePinia(createPinia());
    vi.mocked(invoke).mockResolvedValue(undefined);
    const store = useAppStore();
    store.settings = {
      mode: "pac",
      mixedPort: 1080,
      pacPort: 8090,
      listen: "127.0.0.1",
      udp: true,
      useGfwlist: true,
      customRules: [],
      language: "zh-CN",
      logLevel: "info",
      theme: "system",
      subscriptionsAutoRefreshHours: 12,
    };
    const wrapper = mount(SettingsView, { global: { plugins: [i18n] } });
    expect((wrapper.find("#mixed-port").element as HTMLInputElement).value).toBe("1080");
    await wrapper.find("form").trigger("submit.prevent");
    expect(wrapper.emitted("save")).toBeDefined();
  });
});
