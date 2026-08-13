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
  uuid: null,
  alter_id: null,
  security: null,
  network: null,
  ws_path: null,
  ws_host: null,
  grpc_service_name: null,
  flow: null,
  reality_public_key: null,
  reality_short_id: null,
  obfs: null,
  obfs_password: null,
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
