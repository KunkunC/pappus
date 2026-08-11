import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import SubscriptionsView from "../../views/SubscriptionsView.vue";
import { useAppStore } from "../../stores/app";
import { i18n } from "../../i18n";

vi.mock("../../api", () => ({
  api: {
    getState: vi.fn(async () => ({
      servers: [],
      selected_server: null,
      mode: "manual",
      proxy_enabled: false,
      backend_status: "stopped",
      singbox_bin: null,
      subscriptions: [],
    })),
    getSubscriptions: vi.fn(async () => []),
    addSubscription: vi.fn(async () => ({
      id: "s2",
      name: "new",
      url: "http://y",
      nodes: [],
      updated_at: null,
    })),
    refreshSubscription: vi.fn(async () => 1),
    removeSubscription: vi.fn(async () => undefined),
  },
}));

describe("SubscriptionsView", () => {
  it("渲染订阅并支持刷新", async () => {
    setActivePinia(createPinia());
    const store = useAppStore();
    store.subscriptions = [
      { id: "s1", name: "sub", url: "http://x", nodes: [], updated_at: "123" },
    ];
    const refreshSpy = vi
      .spyOn(store, "refreshSubscription")
      .mockImplementation(async () => {});
    const wrapper = mount(SubscriptionsView, {
      global: { plugins: [i18n] },
    });
    expect(wrapper.text()).toContain("sub");
    await wrapper.find(".refresh").trigger("click");
    expect(refreshSpy).toHaveBeenCalledWith("s1");
  });
});
