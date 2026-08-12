import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import ServerItem from "../ServerItem.vue";
import type { Server } from "../../api";
import { i18n } from "../../i18n";

const server: Server = {
  id: "1",
  type: "trojan",
  name: "demo",
  host: "example.com",
  port: 443,
  password: "pw",
  cipher: null,
  sni: "cdn.example.com",
  udp: true,
  insecure: false,
};

describe("ServerItem", () => {
  it("渲染服务器信息并支持选中", async () => {
    const wrapper = mount(ServerItem, {
      props: { server, selected: false },
      global: { plugins: [i18n] },
    });
    expect(wrapper.text()).toContain("demo");
    expect(wrapper.text()).toContain("example.com");
    await wrapper.find(".select").trigger("click");
    expect(wrapper.emitted("select")![0]).toEqual(["1"]);
  });
});
