import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { i18n } from "../../i18n";

vi.mock("../../api", () => ({
  api: {
    parseShareLink: vi.fn(async (text: string) => ({
      id: "",
      type: text.startsWith("ss") ? "shadowsocks" : "trojan",
      name: "parsed",
      host: "1.2.3.4",
      port: 8388,
      password: "pwd",
      cipher: "aes-256-gcm",
      sni: null,
      udp: true,
      insecure: false,
    })),
  },
}));

import AddServerModal from "../AddServerModal.vue";

describe("AddServerModal link tab", () => {
  it("粘贴分享链接解析后可保存", async () => {
    const wrapper = mount(AddServerModal, {
      props: { open: true, editing: null },
      global: { plugins: [i18n] },
    });
    await wrapper.findAll(".tabs button")[1].trigger("click");
    await wrapper.find("textarea").setValue("ss://YWVzLTI1Ni1nY206cHdk@1.2.3.4:8388");
    await wrapper.find(".parse-btn").trigger("click");
    await new Promise((r) => setTimeout(r, 20));
    expect(wrapper.text()).toContain("1.2.3.4");
    await wrapper.find(".save-parsed").trigger("click");
    const saved = wrapper.emitted("save")![0][0] as any;
    expect(saved.host).toBe("1.2.3.4");
    expect(saved.type).toBe("shadowsocks");
  });
});
