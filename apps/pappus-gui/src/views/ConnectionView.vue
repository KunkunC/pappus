<script setup lang="ts">
import { onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { api, type DiagramState } from "../api";

const { t } = useI18n();
const state = ref<DiagramState | null>(null);
const speeds = ref({ up: 0, down: 0 });
let prev = { up: 0, down: 0, ts: 0 };
let timer: ReturnType<typeof setInterval> | undefined;

function fmtSpeed(bps: number): string {
  if (bps >= 1024 * 1024) return (bps / (1024 * 1024)).toFixed(1) + " MB/s";
  if (bps >= 1024) return (bps / 1024).toFixed(1) + " KB/s";
  return `${Math.round(bps)} B/s`;
}

async function refresh() {
  try {
    const s = await api.getDiagramState();
    const now = Date.now();
    if (prev.ts) {
      const dt = Math.max((now - prev.ts) / 1000, 0.1);
      speeds.value = {
        up: Math.max(0, (s.traffic[0] - prev.up) / dt),
        down: Math.max(0, (s.traffic[1] - prev.down) / dt),
      };
    }
    prev = { up: s.traffic[0], down: s.traffic[1], ts: now };
    state.value = s;
  } catch {
    /* 轮询失败忽略 */
  }
}

onMounted(() => {
  refresh();
  timer = setInterval(refresh, 3000);
});
onUnmounted(() => {
  if (timer) clearInterval(timer);
});
</script>

<template>
  <div class="page">
    <div class="page-head">
      <h2>{{ t("connection.title") }}</h2>
      <div class="traffic">
        <span class="t-up">▲ {{ fmtSpeed(speeds.up) }}</span>
        <span class="t-down">▼ {{ fmtSpeed(speeds.down) }}</span>
      </div>
    </div>

    <div class="diagram">
      <section class="node" :class="state?.proxyEnabled ? 'ok' : 'bad'">
        <span class="dot"></span>
        <h3>{{ t("connection.local") }}</h3>
        <p>{{ state?.proxyEnabled ? t("status.on") : t("status.off") }}</p>
        <p class="muted">
          {{ t("connection.systemProxy") }}:
          {{ state?.systemProxyConsistent === true ? "✓" : state?.systemProxyConsistent === false ? "✗" : "—" }}
        </p>
      </section>
      <div class="flow" :class="speeds.up > 0 ? 'to-server' : ''"></div>

      <section class="node" :class="state?.kernelRunning ? 'ok' : 'bad'">
        <span class="dot"></span>
        <h3>{{ t("connection.kernel") }}</h3>
        <p>{{ state?.kernelRunning ? t("connection.running") : t("connection.stopped") }}</p>
        <p v-if="state?.kernelLastExit !== null && state?.kernelLastExit !== undefined" class="muted">
          {{ t("connection.lastExit") }}: {{ state?.kernelLastExit }}
        </p>
      </section>
      <div class="flow" :class="speeds.down > 0 ? 'to-local' : ''"></div>

      <section class="node" :class="state?.server?.latencyMs ? 'ok' : 'unknown'">
        <span class="dot"></span>
        <h3>{{ t("connection.server") }}</h3>
        <template v-if="state?.server">
          <p>{{ state.server.name }}</p>
          <p class="muted">{{ state.server.host }}:{{ state.server.port }}</p>
          <p class="muted">{{ t("connection.latency") }}: {{ state.server.latencyMs ?? "—" }}ms</p>
        </template>
        <p v-else class="muted">{{ t("connection.noServer") }}</p>
      </section>
    </div>

    <div v-if="state?.recentErrors.length" class="errors">
      <h4>{{ t("connection.recentErrors") }}</h4>
      <ul>
        <li v-for="(e, i) in state.recentErrors" :key="i">{{ e }}</li>
      </ul>
    </div>
    <p v-else class="muted">{{ t("connection.noErrors") }}</p>
  </div>
</template>

<style scoped>
.page { display: flex; flex-direction: column; gap: 18px; }
.page-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.page-head h2 { margin: 0; font-size: 24px; font-weight: 600; }
.traffic { display: flex; gap: 16px; font-size: 14px; color: var(--text-secondary); }
.t-up { color: #30d158; }
.t-down { color: var(--accent); }
.diagram {
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 28px 20px;
  background: var(--surface);
  backdrop-filter: blur(var(--blur)) saturate(1.5);
  -webkit-backdrop-filter: blur(var(--blur)) saturate(1.5);
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow);
}
.node {
  flex: 1;
  position: relative;
  padding: 18px;
  border-radius: var(--radius-md);
  background: var(--bg-accent);
  border: 1px solid var(--border);
  transition: border-color 0.3s ease, background 0.3s ease;
}
.node h3 { margin: 0 0 8px; font-size: 16px; font-weight: 600; }
.node p { margin: 3px 0; font-size: 14px; }
.node .muted { color: var(--text-secondary); font-size: 13px; }
.node .dot {
  position: absolute;
  top: 14px;
  right: 14px;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: #98989d;
  transition: background 0.3s ease, box-shadow 0.3s ease;
}
.node.ok { border-color: rgba(48, 209, 88, 0.5); }
.node.ok .dot { background: #30d158; box-shadow: 0 0 0 4px rgba(48, 209, 88, 0.18); }
.node.bad { border-color: rgba(255, 69, 58, 0.5); }
.node.bad .dot { background: #ff453a; box-shadow: 0 0 0 4px rgba(255, 69, 58, 0.18); }
.flow {
  width: 64px;
  height: 3px;
  border-radius: 2px;
  background: var(--border);
  position: relative;
  overflow: hidden;
  flex-shrink: 0;
}
.flow::after {
  content: "";
  position: absolute;
  top: 0;
  left: -20px;
  width: 20px;
  height: 100%;
  border-radius: 2px;
  background: linear-gradient(90deg, transparent, var(--accent), transparent);
  animation: flow 1.2s linear infinite;
}
.flow.to-server::after { animation-direction: normal; }
.flow.to-local::after { animation-direction: reverse; }
@keyframes flow {
  from { transform: translateX(0); }
  to { transform: translateX(84px); }
}
.errors {
  padding: 14px;
  border-radius: var(--radius-md);
  background: rgba(255, 69, 58, 0.08);
  border: 1px solid rgba(255, 69, 58, 0.25);
}
.errors h4 { margin: 0 0 8px; font-size: 14px; color: #ff453a; }
.errors ul { margin: 0; padding-left: 18px; font-size: 13px; color: var(--text-secondary); }
.errors li { margin: 3px 0; }
@media (prefers-reduced-motion: reduce) {
  .flow::after { animation: none; }
}
</style>
