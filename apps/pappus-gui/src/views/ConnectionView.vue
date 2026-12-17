<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { api, type DiagramState } from "../api";
import { useAppStore } from "../stores/app";
import { bytes } from "../format";
import Icon from "../components/Icon.vue";
import Horizon from "../components/Horizon.vue";
const { t } = useI18n();
const store = useAppStore();
const state = ref<DiagramState | null>(null);
let timer: ReturnType<typeof setInterval>,
  revision = 0;
async function refresh() {
  const seq = ++revision;
  try {
    const next = await api.getDiagramState();
    if (seq === revision) state.value = next;
  } catch {
    if (seq === revision) state.value = null;
  }
}
onMounted(() => {
  refresh();
  timer = setInterval(refresh, 6000);
});
onUnmounted(() => clearInterval(timer));
watch(
  () => [store.selected_server, store.mode, store.proxy_enabled],
  () => {
    state.value = null;
    refresh();
  },
);
const endpoint = computed(() =>
  store.settings ? store.settings.listen + ":" + store.settings.mixedPort : "—",
);
const routeStatus = computed(() => {
  if (!store.proxy_enabled || store.mode === "manual") return endpoint.value;
  const status = state.value?.systemProxyConsistent;
  return status == null ? "—" : t(status ? "connection.consistent" : "connection.inconsistent");
});
const lines = computed(() => {
  const history = store.history;
  const max = Math.max(1024, ...history.flatMap((p) => [p.up, p.down]));
  return (["down", "up"] as const).map((key) => {
    const points = Array.from({ length: 60 }, (_, i) => [
      i * 10,
      62 - (58 * (history[i + history.length - 60]?.[key] ?? 0)) / max,
    ]);
    return { key, d: "M" + points.map(([x, y]) => x + "," + y).join(" L") };
  });
});
</script>
<template>
  <div class="page">
    <div class="page-head" data-tauri-drag-region>
      <h1 data-tauri-drag-region>{{ t("connection.title") }}</h1>
      <RouterLink class="btn" :to="store.count ? '/servers' : '/subscriptions?add=1'"
        ><Icon :name="store.count ? 'swap' : 'plus'" />{{
          t(store.count ? "ui.switchNode" : "subscriptions.add")
        }}</RouterLink
      >
    </div>
    <div class="scroll stack">
      <section class="hero glass">
        <Horizon />
        <div class="hero-copy">
          <div class="eyebrow">
            <i class="dot" :class="{ online: store.proxy_enabled }"></i>{{ t("status.proxy") }} ·
            {{ t("settings.modes." + store.mode) }}
          </div>
          <h2>{{ t(store.busy ? "ui.working" : store.proxy_enabled ? "ui.on" : "ui.off") }}</h2>
          <RouterLink class="chosen" :to="store.count ? '/servers' : '/subscriptions?add=1'">
            <Icon :name="store.current ? 'servers' : 'plus'" />
            <span class="truncate">{{
              store.current?.name || t(store.count ? "ui.choose" : "ui.begin")
            }}</span
            ><Icon name="chevron" :size="14" />
          </RouterLink>
        </div>
        <button
          class="power"
          :class="{ live: store.proxy_enabled }"
          :aria-pressed="store.proxy_enabled"
          :aria-label="
            t(
              store.proxy_enabled
                ? 'ui.stop'
                : store.current
                  ? 'ui.start'
                  : store.count
                    ? 'ui.choose'
                    : 'subscriptions.add',
            )
          "
          :title="
            t(
              store.proxy_enabled
                ? 'ui.stop'
                : store.current
                  ? 'ui.start'
                  : store.count
                    ? 'ui.choose'
                    : 'subscriptions.add',
            )
          "
          :disabled="store.busy"
          @click="
            store.current || store.proxy_enabled
              ? store.toggleProxy(!store.proxy_enabled)
              : $router.push(store.count ? '/servers' : '/subscriptions?add=1')
          "
        >
          <Icon name="power" :size="40" />
        </button>
      </section>
      <section class="glass modes">
        <div>
          <h3>{{ t("settings.mode") }}</h3>
          <p class="subtle">{{ t("settings.modeHint." + store.mode) }}</p>
        </div>
        <div class="segments" role="group" :aria-label="t('settings.mode')">
          <button
            v-for="mode in ['local', 'manual', 'pac', 'global']"
            :key="mode"
            :aria-pressed="mode === store.mode"
            :class="{ active: mode === store.mode }"
            :disabled="store.busy"
            @click="store.setMode(mode)"
          >
            {{ t("ui." + mode) }}
          </button>
        </div>
      </section>
      <section class="glass traffic">
        <div class="between">
          <div class="readings">
            <div v-for="{ key } in lines" :key="key" :class="key">
              <span
                ><Icon :name="key" :size="14" />{{
                  t(key === "down" ? "status.download" : "status.upload")
                }}</span
              >
              <b>{{ bytes(store.speeds[key]) }}/s</b>
            </div>
          </div>
          <span class="subtle">{{ t("ui.samples") }}</span>
        </div>
        <svg class="plot" viewBox="0 0 590 66" preserveAspectRatio="none" aria-hidden="true">
          <path d="M0 12H590 M0 37H590 M0 62H590" stroke="var(--edge)" stroke-dasharray="2 4" />
          <g v-for="{ key, d } in lines" :key="key" :class="key">
            <path :d="d + ' L590 65H0Z'" fill="currentColor" opacity=".08" />
            <path
              :d="d"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              vector-effect="non-scaling-stroke"
            />
          </g>
        </svg>
      </section>
      <section class="glass path" :class="{ live: store.proxy_enabled }">
        <div>
          <Icon name="computer" :size="22" /><b>{{
            t(
              store.proxy_enabled && store.mode !== "manual"
                ? "connection.systemProxy"
                : "connection.local",
            )
          }}</b
          ><small class="truncate">{{ routeStatus }}</small>
        </div>
        <i></i>
        <div>
          <Icon name="box" :size="22" /><b>sing-box</b
          ><small
            >{{ t(store.proxy_enabled ? "connection.running" : "connection.stopped")
            }}<template v-if="state?.kernelLastExit != null">
              · {{ state.kernelLastExit }}</template
            ></small
          >
        </div>
        <i></i>
        <div>
          <Icon name="servers" :size="22" /><b class="truncate" :title="store.current?.name">{{
            store.current?.name ?? t("connection.noServer")
          }}</b>
          <small class="truncate"
            >{{ store.current?.type.toUpperCase() || "—"
            }}<template v-if="state?.server?.latencyMs != null">
              · {{ state.server.latencyMs }} ms</template
            ></small
          >
        </div>
      </section>
      <RouterLink to="/logs" class="between more subtle"
        ><span class="truncate">{{ state?.recentErrors?.[0] || t("connection.noErrors") }}</span
        ><Icon name="chevron" :size="14"
      /></RouterLink>
    </div>
  </div>
</template>
<style scoped>
.hero {
  position: relative;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 28px 9% 32px 32px;
  min-height: 192px;
  border-radius: 24px;
}
.hero-copy {
  position: relative;
  min-width: 0;
  max-width: 68%;
}
.eyebrow,
.chosen,
.readings span {
  display: flex;
  align-items: center;
  gap: 8px;
  font-weight: 550;
}
.eyebrow {
  color: var(--muted);
  font-size: 13px;
}
.hero h2 {
  font-size: 34px;
  letter-spacing: -1px;
  line-height: 1.3;
  margin: 7px 0 16px;
}
.chosen {
  display: inline-flex;
  max-width: 100%;
  padding: 7px 11px;
  border-radius: 20px;
  background: var(--panel);
  border: 1px solid var(--rim);
}
.power {
  position: relative;
  width: 92px;
  height: 92px;
  padding: 0;
  border-radius: 50%;
  background: linear-gradient(150deg, #fffffffa, #fff9);
  box-shadow:
    0 0 0 10px #ffffff26,
    0 0 0 11px #ffffff65,
    0 10px 22px #2356a435,
    inset 0 1px 2px white;
  color: #116ae0;
  border: 1px solid #fffc;
  backdrop-filter: blur(12px);
}
.power.live {
  background: linear-gradient(150deg, #29aaff, #0064ea);
  color: white;
}
.power:hover {
  transform: scale(1.04);
}
.modes {
  display: flex;
  gap: 14px;
  align-items: center;
  justify-content: space-between;
  padding: 17px 21px;
  flex-wrap: wrap;
}
.modes > div:first-child {
  flex: 1 1 200px;
}
.modes p {
  margin-top: 4px;
}
.modes button {
  min-width: 60px;
}
.traffic {
  padding: 18px 21px 12px;
}
.readings {
  display: flex;
  gap: clamp(24px, 4vw, 44px);
}
.readings > div {
  min-width: 105px;
}
.readings span {
  font-size: 12px;
  gap: 4px;
}
.readings b {
  display: block;
  color: var(--ink);
  font-size: 20px;
  letter-spacing: -0.55px;
  margin-top: 3px;
  font-variant-numeric: tabular-nums;
}
.down {
  color: var(--blue);
}
.up {
  color: var(--green);
}
.plot {
  width: 100%;
  height: 62px;
  margin-top: 3px;
}
.path {
  display: grid;
  grid-template-columns: 1fr 0.52fr 1fr 0.52fr 1fr;
  align-items: center;
  padding: 17px;
}
.path div {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  min-width: 0;
}
.path small,
.path b {
  max-width: 100%;
}
.path svg {
  color: var(--blue);
  margin-bottom: 3px;
}
.path i {
  border-top: 2px dotted var(--edge);
}
.path.live i {
  border-color: var(--blue);
}
.more {
  padding: 0 8px;
}
@media (max-height: 700px) {
  .hero {
    min-height: 160px;
    padding-block: 16px;
  }
  .plot {
    height: 40px;
  }
  .path {
    padding: 12px;
  }
}
</style>
