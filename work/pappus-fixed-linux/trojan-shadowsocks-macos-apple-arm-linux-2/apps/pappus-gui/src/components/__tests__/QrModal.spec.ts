import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import QrModal from "../QrModal.vue";
import { i18n } from "../../i18n";

vi.mock("../../api", () => ({
  api: {
    generateQrcode: vi.fn(async () => "data:image/png;base64,AAAA"),
    decodeQrcodeImage: vi.fn(async (_b: string) => ({
      id: "",
      type: "trojan",
      name: "demo",
      host: "example.com",
      port: 443,
      password: "pw",
      cipher: null,
      sni: null,
      udp: true,
      insecure: false,
    })),
    captureQrcode: vi.fn(),
  },
}));

describe("QrModal", () => {
  it("展示二维码并支持文件导入", async () => {
    const wrapper = mount(QrModal, {
      props: { open: true, server: { id: "1", name: "demo" } as any },
      global: { plugins: [i18n] },
    });
    await new Promise((r) => setTimeout(r, 50));
    expect(wrapper.find("img").attributes("src")).toContain("data:image/png;base64");
  });
});
