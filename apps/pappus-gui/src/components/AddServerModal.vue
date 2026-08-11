<script setup lang="ts">
import { reactive, watch } from "vue";
import type { Server } from "../api";

const props = defineProps<{ open: boolean; editing: Server | null }>();
const emit = defineEmits<{ save: [server: Server]; close: [] }>();

const form = reactive({
  type_: "trojan" as "trojan" | "shadowsocks",
  name: "",
  host: "",
  port: 443,
  password: "",
  cipher: "aes-256-gcm",
  sni: "",
  udp: true,
});

watch(
  () => [props.open, props.editing] as const,
  () => {
    if (!props.open) return;
    const e = props.editing;
    form.type_ = e?.type ?? "trojan";
    form.name = e?.name ?? "";
    form.host = e?.host ?? "";
    form.port = e?.port ?? 443;
    form.password = e?.password ?? "";
    form.cipher = e?.cipher ?? "aes-256-gcm";
    form.sni = e?.sni ?? "";
    form.udp = e?.udp ?? true;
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
  });
}
</script>

<template>
  <div v-if="open" class="overlay">
    <form class="modal" @submit.prevent="submit">
      <h2>{{ editing ? "Edit Server" : "Add Server" }}</h2>
      <label>Type
        <select v-model="form.type_">
          <option value="trojan">Trojan</option>
          <option value="shadowsocks">Shadowsocks</option>
        </select>
      </label>
      <label>Name <input id="name" v-model="form.name" /><span v-if="errors.name">{{ errors.name }}</span></label>
      <label>Host <input id="host" v-model="form.host" /><span v-if="errors.host">{{ errors.host }}</span></label>
      <label>Port <input id="port" v-model.number="form.port" type="number" /><span v-if="errors.port">{{ errors.port }}</span></label>
      <label>Password <input id="password" v-model="form.password" type="password" /><span v-if="errors.password">{{ errors.password }}</span></label>
      <label v-if="form.type_ === 'shadowsocks'">Cipher <input id="cipher" v-model="form.cipher" /></label>
      <label v-if="form.type_ === 'trojan'">SNI <input id="sni" v-model="form.sni" /></label>
      <label><input v-model="form.udp" type="checkbox" /> UDP</label>
      <div class="actions">
        <button type="button" @click="emit('close')">Cancel</button>
        <button type="submit">{{ editing ? "Save" : "Add" }}</button>
      </div>
    </form>
  </div>
</template>

<style scoped>
.overlay { position: fixed; inset: 0; background: rgba(0,0,0,.35); display: grid; place-items: center; }
.modal { background: #fff; padding: 20px; border-radius: 8px; width: 360px; display: flex; flex-direction: column; gap: 10px; }
.actions { display: flex; justify-content: flex-end; gap: 8px; }
span { color: #c00; font-size: 12px; }
</style>
