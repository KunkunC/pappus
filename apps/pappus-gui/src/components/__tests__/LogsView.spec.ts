import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import LogsView from "../../views/LogsView.vue";
import { createPinia, setActivePinia } from "pinia";
import { useAppStore } from "../../stores/app";
import { i18n } from "../../i18n";

describe("LogsView", () => {
  it("渲染日志并支持过滤", async () => {
    setActivePinia(createPinia());
    const store = useAppStore();
    store.logs = ["INFO ok", "ERROR boom", "INFO fine"];
    vi.spyOn(store, "refreshLogs").mockResolvedValue(undefined);
    const wrapper = mount(LogsView, { global: { plugins: [i18n] } });
    expect(wrapper.text()).toContain("boom");
    await wrapper.find("input").setValue("ERROR");
    expect(wrapper.text()).toContain("boom");
    expect(wrapper.text()).not.toContain("fine");
    wrapper.unmount();
  });
});
