<script setup lang="ts">
import { useI18n } from "vue-i18n";
import Icon from "./Icon.vue";
import type { Server } from "../api";
defineProps<{
  server: Server;
  selected: boolean;
  latency?: number | string;
  readonly?: boolean;
  busy?: boolean;
}>();
const emit = defineEmits<{
  select: [id: string];
  edit: [server: Server];
  remove: [id: string];
  test: [id: string];
  qr: [server: Server];
}>();
const { t } = useI18n();
</script>
<template>
  <li class="server" :class="{ selected }">
    <button
      class="select"
      data-test="select"
      :disabled="busy"
      :aria-pressed="selected"
      :title="server.name + ' · ' + server.host + ':' + server.port"
      @click="emit('select', server.id)"
    >
      <span class="radio"><Icon v-if="selected" name="check" :size="13" /></span>
      <span class="info"
        ><b class="truncate">{{ server.name }}</b>
        <small class="truncate"
          >{{ server.type.toUpperCase() }} · {{ server.host }}:{{ server.port }}</small
        >
      </span>
    </button>
    <div class="row-tools">
      <button
        class="test"
        :disabled="latency === '…'"
        :aria-label="t('servers.ping')"
        :title="t('ui.tcp')"
        :class="{ fast: typeof latency === 'number' && latency < 200, slow: latency === 'timeout' }"
        @click="emit('test', server.id)"
      >
        <Icon name="speed" />{{
          typeof latency === "number"
            ? latency + " ms"
            : latency === "timeout"
              ? t("servers.timeout")
              : (latency ?? t("servers.ping"))
        }}
      </button>
      <button
        class="icon"
        :title="t('qr.title')"
        :aria-label="t('qr.title')"
        @click="emit('qr', server)"
      >
        <Icon name="qr" />
      </button>
      <template v-if="!readonly">
        <button
          class="icon"
          :title="t('servers.edit')"
          :aria-label="t('servers.edit')"
          @click="emit('edit', server)"
        >
          <Icon name="edit" />
        </button>
        <button
          class="icon danger"
          :title="t('servers.delete')"
          :aria-label="t('servers.delete')"
          @click="emit('remove', server.id)"
        >
          <Icon name="trash" />
        </button>
      </template>
    </div>
  </li>
</template>
<style scoped>
.server {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 12px;
  border-radius: 13px;
  min-width: 0;
}
.server + .server {
  position: relative;
}
.server + .server:not(.selected)::before {
  content: "";
  height: 1px;
  position: absolute;
  top: 0;
  inset-inline: 48px 14px;
  background: var(--line);
}
.server.selected + .server::before {
  display: none;
}
.server:hover {
  background: var(--hover);
}
.server.selected {
  background: var(--tint);
  box-shadow: inset 0 0 0 1px var(--blue-edge);
}
.select {
  flex: 1;
  min-width: 0;
  text-align: left;
  justify-content: flex-start;
  gap: 13px;
  white-space: normal;
  padding: 7px;
  background: none;
  border: 0;
  box-shadow: none;
}
.radio {
  display: grid;
  place-items: center;
  border-radius: 50%;
  width: 18px;
  height: 18px;
  border: 1.5px solid var(--edge);
  flex-shrink: 0;
}
.selected .radio {
  background: var(--blue);
  border-color: transparent;
  color: white;
}
.info {
  min-width: 0;
  display: grid;
  gap: 3px;
}
.info b {
  font-size: 14px;
}
.test {
  background: var(--field);
  color: var(--muted);
  padding: 5px 9px;
  font-size: 12px;
  box-shadow: none;
  min-width: 74px;
}
.test.fast {
  color: var(--green);
}
.test.slow {
  color: var(--red);
}
</style>
