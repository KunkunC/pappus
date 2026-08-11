import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia } from "pinia";
import App from "../../App.vue";
import { router } from "../../router";
import { i18n } from "../../i18n";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => ({
    servers: [],
    subscriptions: [],
    selected_server: null,
    mode: "manual",
    proxy_enabled: false,
    backend_status: "stopped",
    singbox_bin: null,
    kernel: null,
    warning: null,
  })),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

describe("App layout", () => {
  it("渲染侧边导航与状态卡", () => {
    const wrapper = mount(App, {
      global: { plugins: [createPinia(), router, i18n] },
    });
    expect(wrapper.find("nav").exists()).toBe(true);
    expect(wrapper.find(".status-card").exists()).toBe(true);
  });
});
