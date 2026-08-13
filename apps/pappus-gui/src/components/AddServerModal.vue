<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { api, type Server } from "../api";
import QrModal from "./QrModal.vue";

const props = defineProps<{ open: boolean; editing: Server | null }>();
const emit = defineEmits<{ save: [server: Server]; close: [] }>();
const { t } = useI18n();
const tab = ref<"manual" | "link" | "scan">("manual");
const tabIndex = computed(() =>
  tab.value === "manual" ? 0 : tab.value === "link" ? 1 : 2
);
const linkInput = ref("");
const parsed = ref<Server | null>(null);
const parseError = ref("");
const parsing = ref(false);

type Proto = "trojan" | "shadowsocks" | "vless" | "vmess" | "hysteria2";

const form = reactive({
  type_: "trojan" as Proto,
  name: "",
  host: "",
  port: 443,
  password: "",
  cipher: "aes-256-gcm",
  sni: "",
  udp: true,
  insecure: false,
  uuid: "",
  alter_id: 0,
  security: "none",
  network: "tcp",
  ws_path: "/",
  ws_host: "",
  grpc_service_name: "",
  flow: "",
  reality_public_key: "",
  reality_short_id: "",
  obfs: "none",
  obfs_password: "",
});

watch(
  () => [props.open, props.editing] as const,
  () => {
    if (!props.open) return;
    tab.value = "manual";
    linkInput.value = "";
    parsed.value = null;
    parseError.value = "";
    const e = props.editing;
    form.type_ = e?.type ?? "trojan";
    form.name = e?.name ?? "";
    form.host = e?.host ?? "";
    form.port = e?.port ?? 443;
    form.password = e?.password ?? "";
    form.cipher = e?.cipher ?? "aes-256-gcm";
    form.sni = e?.sni ?? "";
    form.udp = e?.udp ?? true;
    form.insecure = e?.insecure ?? false;
    form.uuid = e?.uuid ?? "";
    form.alter_id = e?.alter_id ?? 0;
    form.security = e?.security ?? "none";
    form.network = e?.network ?? "tcp";
    form.ws_path = e?.ws_path ?? "/";
    form.ws_host = e?.ws_host ?? "";
    form.grpc_service_name = e?.grpc_service_name ?? "";
    form.flow = e?.flow ?? "";
    form.reality_public_key = e?.reality_public_key ?? "";
    form.reality_short_id = e?.reality_short_id ?? "";
    form.obfs = e?.obfs ?? "none";
    form.obfs_password = e?.obfs_password ?? "";
  }
);

const errors = reactive<Record<string, string>>({});

function validate(): boolean {
  Object.keys(errors).forEach((k) => delete errors[k]);
  if (!form.name.trim()) errors.name = "required";
  if (!form.host.trim()) errors.host = "required";
  const needsPassword =
    form.type_ === "trojan" ||
    form.type_ === "shadowsocks" ||
    form.type_ === "hysteria2";
  if (needsPassword && !form.password.trim()) errors.password = "required";
  if (
    (form.type_ === "vless" || form.type_ === "vmess") &&
    !form.uuid.trim()
  )
    errors.uuid = "required";
  if (form.port < 1 || form.port > 65535) errors.port = "invalid";
  if (form.type_ === "shadowsocks" && !form.cipher.trim()) errors.cipher = "required";
  if (form.type_ === "hysteria2" && form.obfs === "salamander" && !form.obfs_password.trim())
    errors.obfs_password = "required";
  if (
    form.type_ === "vless" &&
    form.security === "reality" &&
    !form.reality_public_key.trim()
  )
    errors.reality_public_key = "required";
  return Object.keys(errors).length === 0;
}

const isV2ray = () => form.type_ === "vless" || form.type_ === "vmess";

function submit() {
  if (!validate()) return;
  emit("save", {
    id: props.editing?.id ?? "",
    type: form.type_,
    name: form.name.trim(),
    host: form.host.trim(),
    port: form.port,
    password: form.password,
    cipher: form.type_ === "shadowsocks" ? form.cipher : null,
    sni:
      form.type_ === "trojan" || form.type_ === "hysteria2"
        ? form.sni || null
        : isV2ray()
          ? form.sni || null
          : null,
    udp: form.udp,
    insecure: form.insecure,
    uuid: isV2ray() ? form.uuid.trim() || null : null,
    alter_id: form.type_ === "vmess" ? form.alter_id : null,
    security:
      isV2ray() && form.security !== "none" ? form.security : null,
    network: isV2ray() ? form.network : null,
    ws_path:
      isV2ray() && form.network === "ws" ? form.ws_path || null : null,
    ws_host:
      isV2ray() && form.network === "ws" ? form.ws_host || null : null,
    grpc_service_name:
      isV2ray() && form.network === "grpc"
        ? form.grpc_service_name || null
        : null,
    flow: form.type_ === "vless" ? form.flow || null : null,
    reality_public_key:
      form.type_ === "vless" && form.security === "reality"
        ? form.reality_public_key || null
        : null,
    reality_short_id:
      form.type_ === "vless" && form.security === "reality"
        ? form.reality_short_id || null
        : null,
    obfs:
      form.type_ === "hysteria2" && form.obfs !== "none"
        ? form.obfs
        : null,
    obfs_password:
      form.type_ === "hysteria2" ? form.obfs_password || null : null,
  });
}

function errorText(code: string) {
  return code === "invalid" ? t("servers.invalid") : t("servers.required");
}

async function parseLink() {
  parseError.value = "";
  parsed.value = null;
  const text = linkInput.value.trim();
  if (!text) {
    parseError.value = t("servers.required");
    return;
  }
  parsing.value = true;
  try {
    parsed.value = await api.parseShareLink(text);
  } catch (e) {
    parseError.value = String(e);
  } finally {
    parsing.value = false;
  }
}

function saveParsed() {
  if (!parsed.value) return;
  emit("save", parsed.value);
  parsed.value = null;
  linkInput.value = "";
  tab.value = "manual";
}

function onScanned(server: Server) {
  emit("save", server);
  tab.value = "manual";
}
</script>

<template>
  <div v-if="open" class="modal-overlay">
    <form class="modal" @submit.prevent="submit">
      <h2>{{ editing ? t("servers.edit") : t("servers.add") }}</h2>

      <div class="tabs" role="tablist">
        <span
          class="tab-indicator"
          :style="{ transform: `translateX(calc(${tabIndex} * 100% + ${tabIndex} * 4px))` }"
        ></span>
        <button type="button" :class="{ active: tab === 'manual' }" @click="tab = 'manual'">
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z" />
          </svg>
          {{ t("servers.tabManual") }}
        </button>
        <button type="button" :class="{ active: tab === 'link' }" @click="tab = 'link'">
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
            <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
          </svg>
          {{ t("servers.tabLink") }}
        </button>
        <button type="button" :class="{ active: tab === 'scan' }" @click="tab = 'scan'">
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="3" width="7" height="7" rx="1.5" />
            <rect x="14" y="3" width="7" height="7" rx="1.5" />
            <rect x="3" y="14" width="7" height="7" rx="1.5" />
            <rect x="14" y="14" width="7" height="7" rx="1.5" />
          </svg>
          {{ t("servers.tabScan") }}
        </button>
      </div>

      <template v-if="tab === 'manual'">
        <label>{{ t("servers.type") }}
          <select v-model="form.type_">
            <option value="trojan">Trojan</option>
            <option value="shadowsocks">Shadowsocks</option>
            <option value="vless">VLESS</option>
            <option value="vmess">VMess</option>
            <option value="hysteria2">Hysteria2</option>
          </select>
        </label>
        <label>{{ t("servers.name") }} <input id="name" v-model="form.name" /><span v-if="errors.name" class="error">{{ errorText(errors.name) }}</span></label>
        <label>{{ t("servers.host") }} <input id="host" v-model="form.host" /><span v-if="errors.host" class="error">{{ errorText(errors.host) }}</span></label>
        <label>{{ t("servers.port") }} <input id="port" v-model.number="form.port" type="number" /><span v-if="errors.port" class="error">{{ errorText(errors.port) }}</span></label>
        <label v-if="form.type_ !== 'vless' && form.type_ !== 'vmess'">
          {{ t("servers.password") }} <input id="password" v-model="form.password" type="password" /><span v-if="errors.password" class="error">{{ errorText(errors.password) }}</span>
        </label>
        <label v-if="form.type_ === 'vless' || form.type_ === 'vmess'">
          {{ t("servers.uuid") }} <input id="uuid" v-model="form.uuid" spellcheck="false" placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" /><span v-if="errors.uuid" class="error">{{ errorText(errors.uuid) }}</span>
        </label>
        <label v-if="form.type_ === 'vmess'">
          {{ t("servers.alterId") }} <input id="alter-id" v-model.number="form.alter_id" type="number" min="0" />
        </label>
        <label v-if="form.type_ === 'shadowsocks'">{{ t("servers.cipher") }} <input id="cipher" v-model="form.cipher" /></label>
        <label v-if="form.type_ === 'trojan' || form.type_ === 'hysteria2' || form.type_ === 'vless' || form.type_ === 'vmess'">
          {{ t("servers.sni") }} <input id="sni" v-model="form.sni" />
        </label>
        <label v-if="form.type_ === 'vless' || form.type_ === 'vmess'">
          {{ t("servers.security") }}
          <select v-model="form.security">
            <option value="none">none</option>
            <option value="tls">tls</option>
            <option v-if="form.type_ === 'vless'" value="reality">reality</option>
          </select>
        </label>
        <label v-if="form.type_ === 'vless' || form.type_ === 'vmess'">
          {{ t("servers.network") }}
          <select v-model="form.network">
            <option value="tcp">tcp</option>
            <option value="ws">ws</option>
            <option value="grpc">grpc</option>
            <option value="http">http</option>
          </select>
        </label>
        <label v-if="isV2ray() && form.network === 'ws'">
          {{ t("servers.wsPath") }} <input id="ws-path" v-model="form.ws_path" spellcheck="false" />
        </label>
        <label v-if="isV2ray() && form.network === 'ws'">
          {{ t("servers.wsHost") }} <input id="ws-host" v-model="form.ws_host" spellcheck="false" />
        </label>
        <label v-if="isV2ray() && form.network === 'grpc'">
          {{ t("servers.grpcServiceName") }} <input id="grpc-service" v-model="form.grpc_service_name" spellcheck="false" />
        </label>
        <label v-if="form.type_ === 'vless' && form.security === 'reality'">
          {{ t("servers.realityPbk") }} <input id="reality-pbk" v-model="form.reality_public_key" spellcheck="false" /><span v-if="errors.reality_public_key" class="error">{{ errorText(errors.reality_public_key) }}</span>
        </label>
        <label v-if="form.type_ === 'vless' && form.security === 'reality'">
          {{ t("servers.realitySid") }} <input id="reality-sid" v-model="form.reality_short_id" spellcheck="false" />
        </label>
        <label v-if="form.type_ === 'vless'">
          {{ t("servers.flow") }} <input id="flow" v-model="form.flow" spellcheck="false" placeholder="xtls-rprx-vision" />
        </label>
        <label v-if="form.type_ === 'hysteria2'">
          {{ t("servers.obfs") }}
          <select v-model="form.obfs">
            <option value="none">none</option>
            <option value="salamander">salamander</option>
          </select>
        </label>
        <label v-if="form.type_ === 'hysteria2' && form.obfs === 'salamander'">
          {{ t("servers.obfsPassword") }} <input id="obfs-password" v-model="form.obfs_password" /><span v-if="errors.obfs_password" class="error">{{ errorText(errors.obfs_password) }}</span>
        </label>
        <label class="check"><input v-model="form.udp" type="checkbox" /> {{ t("servers.udp") }}</label>
        <label v-if="form.type_ === 'trojan' || form.type_ === 'hysteria2' || form.type_ === 'vless' || form.type_ === 'vmess'" class="check">
          <input v-model="form.insecure" type="checkbox" />
          {{ t("servers.insecure") }}
        </label>
        <div class="actions">
          <button type="button" @click="emit('close')">{{ t("servers.cancel") }}</button>
          <button type="submit">{{ editing ? t("servers.save") : t("servers.add") }}</button>
        </div>
      </template>

      <template v-else-if="tab === 'link'">
        <label>
          {{ t("servers.shareLink") }}
          <textarea
            v-model="linkInput"
            rows="4"
            spellcheck="false"
            placeholder="ss:// / trojan:// / vless:// / vmess:// / hysteria2://"
          ></textarea>
        </label>
        <p v-if="parseError" class="error">{{ parseError }}</p>
        <div v-if="parsed" class="preview">
          <div class="preview-row">
            <span>{{ parsed.type }}</span>
            <span>{{ parsed.name || parsed.host }}</span>
            <span>{{ parsed.host }}:{{ parsed.port }}</span>
          </div>
          <div class="actions">
            <button type="button" @click="parsed = null">{{ t("servers.cancel") }}</button>
          <button type="button" class="primary save-parsed" @click="saveParsed">{{ t("servers.add") }}</button>
          </div>
        </div>
        <div v-else class="actions">
          <button type="button" @click="emit('close')">{{ t("servers.cancel") }}</button>
          <button type="button" class="primary parse-btn" :disabled="parsing" @click="parseLink">
            {{ parsing ? "…" : t("servers.parse") }}
          </button>
        </div>
      </template>

      <template v-else>
        <QrModal
          :open="true"
          :server="null"
          :embedded="true"
          @close="tab = 'manual'"
          @imported="onScanned"
        />
      </template>

    </form>
  </div>
</template>

<style scoped>
.tabs { position: relative; }
.tabs button {
  position: relative;
  z-index: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 0 8px;
  background: transparent;
  border: 0;
}
.tabs button svg { flex-shrink: 0; }
.tabs button.active {
  background: transparent !important;
  box-shadow: none !important;
  color: var(--accent);
}
.tab-indicator {
  position: absolute;
  top: 4px;
  left: 4px;
  width: calc((100% - 16px) / 3);
  height: calc(100% - 8px);
  border-radius: calc(var(--radius-md) - 5px);
  background: var(--accent-soft);
  transition: transform 0.24s cubic-bezier(0.4, 0, 0.2, 1);
  will-change: transform;
  pointer-events: none;
}
.check { flex-direction: row; align-items: center; gap: 8px; color: var(--text); }
.preview {
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  padding: 10px;
  background: var(--bg-accent);
}
.preview-row {
  display: flex;
  gap: 10px;
  font-size: 13px;
  color: var(--text);
  margin-bottom: 8px;
  word-break: break-all;
}
.primary { background: var(--accent) !important; color: #fff !important; }
.primary:hover { filter: brightness(1.08); color: #fff !important; }
</style>
