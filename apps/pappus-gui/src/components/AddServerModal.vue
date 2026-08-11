<script setup lang="ts">
import { reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { api, type Server } from "../api";
import QrModal from "./QrModal.vue";

const props = defineProps<{ open: boolean; editing: Server | null }>();
const emit = defineEmits<{ save: [server: Server]; close: [] }>();
const { t } = useI18n();
const tab = ref<"manual" | "link" | "scan">("manual");
const linkInput = ref("");
const parsed = ref<Server | null>(null);
const parseError = ref("");
const parsing = ref(false);

const form = reactive({
  type_: "trojan" as "trojan" | "shadowsocks",
  name: "",
  host: "",
  port: 443,
  password: "",
  cipher: "aes-256-gcm",
  sni: "",
  udp: true,
  insecure: false,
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
  }
);

const required = ["name", "host", "password"] as const;
const errors = reactive<Record<string, string>>({});

function validate(): boolean {
  Object.keys(errors).forEach((k) => delete errors[k]);
  for (const key of required) {
    if (!form[key].trim()) errors[key] = "required";
  }
  if (form.port < 1 || form.port > 65535) errors.port = "invalid";
  if (form.type_ === "shadowsocks" && !form.cipher.trim()) errors.cipher = "required";
  return Object.keys(errors).length === 0;
}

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
    sni: form.type_ === "trojan" ? form.sni || null : null,
    udp: form.udp,
    insecure: form.insecure,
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
        <button type="button" :class="{ active: tab === 'manual' }" @click="tab = 'manual'">
          {{ t("servers.tabManual") }}
        </button>
        <button type="button" :class="{ active: tab === 'link' }" @click="tab = 'link'">
          {{ t("servers.tabLink") }}
        </button>
        <button type="button" :class="{ active: tab === 'scan' }" @click="tab = 'scan'">
          {{ t("servers.tabScan") }}
        </button>
      </div>

      <template v-if="tab === 'manual'">
        <label>{{ t("servers.type") }}
          <select v-model="form.type_">
            <option value="trojan">Trojan</option>
            <option value="shadowsocks">Shadowsocks</option>
          </select>
        </label>
        <label>{{ t("servers.name") }} <input id="name" v-model="form.name" /><span v-if="errors.name" class="error">{{ errorText(errors.name) }}</span></label>
        <label>{{ t("servers.host") }} <input id="host" v-model="form.host" /><span v-if="errors.host" class="error">{{ errorText(errors.host) }}</span></label>
        <label>{{ t("servers.port") }} <input id="port" v-model.number="form.port" type="number" /><span v-if="errors.port" class="error">{{ errorText(errors.port) }}</span></label>
        <label>{{ t("servers.password") }} <input id="password" v-model="form.password" type="password" /><span v-if="errors.password" class="error">{{ errorText(errors.password) }}</span></label>
        <label v-if="form.type_ === 'shadowsocks'">{{ t("servers.cipher") }} <input id="cipher" v-model="form.cipher" /></label>
        <label v-if="form.type_ === 'trojan'">{{ t("servers.sni") }} <input id="sni" v-model="form.sni" /></label>
        <label class="check"><input v-model="form.udp" type="checkbox" /> {{ t("servers.udp") }}</label>
        <label v-if="form.type_ === 'trojan'" class="check">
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
            placeholder="ss://... 或 trojan://..."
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
          @close="tab = 'manual'"
          @imported="onScanned"
        />
      </template>

      <div v-if="tab !== 'manual'" class="actions cancel-only">
        <button type="button" @click="emit('close')">{{ t("servers.cancel") }}</button>
      </div>
    </form>
  </div>
</template>

<style scoped>
.tabs {
  display: flex;
  gap: 4px;
  padding: 3px;
  background: var(--bg-accent);
  border-radius: var(--radius-md);
}
.tabs button {
  flex: 1;
  padding: 6px 0;
  border-radius: calc(var(--radius-md) - 3px);
  font-size: 13px;
  color: var(--text-secondary);
  transition: background var(--transition), color var(--transition);
}
.tabs button.active {
  background: var(--surface-strong);
  color: var(--text);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.12);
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
.cancel-only { justify-content: flex-end; }
</style>
