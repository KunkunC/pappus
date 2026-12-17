import { describe, it, expect, vi, beforeEach } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { createMemoryHistory, createRouter } from "vue-router";
import { invoke } from "@tauri-apps/api/core";
import { i18n } from "../../i18n";
import { useAppStore } from "../../stores/app";
import ServersView from "../../views/ServersView.vue";
import SubscriptionsView from "../../views/SubscriptionsView.vue";
import AddSubscriptionModal from "../AddSubscriptionModal.vue";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

describe("subscription UI", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.mocked(invoke).mockReset();
  });

  it("keeps the input private and retryable when a provider is unavailable", async () => {
    const store = useAppStore();
    vi.spyOn(store, "addSubscription").mockRejectedValue("no supported nodes");
    const wrapper = mount(SubscriptionsView, { props: { add: true }, global: { plugins: [i18n] } });
    const url = wrapper.get("#url");
    expect(url.attributes("type")).toBe("password");
    await url.setValue("file:///bad");
    await wrapper.get("form").trigger("submit");
    expect(store.addSubscription).not.toHaveBeenCalled();
    await url.setValue("https://test.example.org/feed?token=dummy");
    await wrapper.get("form").trigger("submit");
    await flushPromises();
    expect(wrapper.get('[role="alert"]').text()).toContain("未找到");
    expect((url.element as HTMLInputElement).value).toContain("dummy");
    expect(wrapper.text()).not.toContain("dummy");
    expect(store.subscriptions).toHaveLength(0);
    wrapper.unmount();
  });

  it("can rename without returning the previous subscription secret to the form", async () => {
    const editing = { id: "a", name: "Old", url: "test.example.org", nodes: [], updated_at: null };
    const wrapper = mount(AddSubscriptionModal, {
      props: { open: true, editing },
      global: { plugins: [i18n] },
    });
    expect((wrapper.get("#url").element as HTMLInputElement).value).toBe("");
    await wrapper.get("#name").setValue("New");
    await wrapper.get("form").trigger("submit");
    expect(wrapper.emitted("save")?.[0]).toEqual([{ name: "New", url: "" }]);
    wrapper.unmount();
  });

  it("filters per provider, hides editing and resolves the active node from backend state", async () => {
    const store = useAppStore();
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [{ path: "/servers", component: ServersView }],
    });
    await router.push("/servers?source=b");
    const node = { id: "1", type: "trojan", name: "Tokyo", host: "a.example", port: 443 };
    const state = {
      servers: [],
      subscriptions: [
        { id: "a", name: "A", nodes: [node] },
        {
          id: "b",
          name: "B",
          nodes: [
            { ...node, id: "2", host: "b.example" },
            { ...node, id: "3", name: "Osaka" },
          ],
        },
      ],
      selected_server: "1",
      mode: "manual",
      proxy_enabled: true,
    };
    vi.mocked(invoke).mockImplementation(async (cmd, args: any) => {
      if (cmd === "select_server") state.selected_server = args.id;
      return cmd === "get_state" ? { ...state } : undefined;
    });
    await store.load();
    const wrapper = mount(ServersView, { global: { plugins: [router, i18n] } });
    expect(wrapper.findAll(".server")).toHaveLength(2);
    expect(wrapper.find(".danger").exists()).toBe(false);
    await wrapper.get("input").setValue("Tokyo");
    expect(wrapper.findAll(".server")).toHaveLength(1);
    await wrapper.get(".select").trigger("click");
    await flushPromises();
    expect(invoke).toHaveBeenCalledWith("select_server", { id: "2" });
    expect(store.current?.host).toBe("b.example");
    expect(wrapper.get(".select").attributes("aria-pressed")).toBe("true");
    expect(store.proxy_enabled).toBe(true);
    wrapper.unmount();
  });
});
