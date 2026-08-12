import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import AddServerModal from "../AddServerModal.vue";
import { i18n } from "../../i18n";

describe("AddServerModal", () => {
  it("缺少必填项时不提交", async () => {
    const wrapper = mount(AddServerModal, {
      props: { open: true, editing: null },
      global: { plugins: [i18n] },
    });
    await wrapper.find("form").trigger("submit.prevent");
    expect(wrapper.emitted("save")).toBeUndefined();
  });

  it("填写必填项后提交 Server", async () => {
    const wrapper = mount(AddServerModal, {
      props: { open: true, editing: null },
      global: { plugins: [i18n] },
    });
    await wrapper.find("#name").setValue("demo");
    await wrapper.find("#host").setValue("example.com");
    await wrapper.find("#port").setValue("443");
    await wrapper.find("#password").setValue("pw");
    await wrapper.find("form").trigger("submit.prevent");
    const saved = wrapper.emitted("save")![0][0] as any;
    expect(saved.name).toBe("demo");
    expect(saved.type).toBe("trojan");
  });
});
