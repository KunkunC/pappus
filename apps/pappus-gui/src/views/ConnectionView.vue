<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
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

function flowDur(bps: number): string {
  if (bps >= 1024 * 1024) return "0.8s";
  if (bps >= 1024) return "1.2s";
  return "1.8s";
}

const durUp = computed(() => flowDur(speeds.value.up));
const durDown = computed(() => flowDur(speeds.value.down));
const hasUp = computed(() => speeds.value.up > 0);
const hasDown = computed(() => speeds.value.down > 0);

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
        <span class="t-up">
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
            <path d="m5 15 7-7 7 7" />
          </svg>
          {{ t("status.upload") }} {{ fmtSpeed(speeds.up) }}
        </span>
        <span class="t-down">
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
            <path d="m5 9 7 7 7-7" />
          </svg>
          {{ t("status.download") }} {{ fmtSpeed(speeds.down) }}
        </span>
      </div>
    </div>

    <div class="diagram">
      <section class="node" :class="state?.proxyEnabled ? 'ok' : 'bad'">
        <div class="icon-tile">
          <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="4" width="18" height="12" rx="2" />
            <path d="M8 20h8M12 16v4" />
          </svg>
          <span class="pulse" v-if="state?.proxyEnabled"></span>
        </div>
        <div class="node-body">
          <h3>{{ t("connection.local") }}</h3>
          <p class="status">{{ state?.proxyEnabled ? t("status.on") : t("status.off") }}</p>
          <p class="muted">
            {{ t("connection.systemProxy") }}:
            <span class="verdict" :class="state?.systemProxyConsistent === true ? 'yes' : state?.systemProxyConsistent === false ? 'no' : ''">
              {{ state?.systemProxyConsistent === true ? t("connection.consistent") : state?.systemProxyConsistent === false ? t("connection.inconsistent") : "—" }}
            </span>
          </p>
        </div>
      </section>
      <div class="flow" :class="hasUp ? 'active to-server' : ''" :style="{ '--dur': durUp }">
        <span class="flow-label">{{ t("status.upload") }}</span>
        <span class="fdot" v-for="i in 3" :key="i" :style="{ animationDelay: `${i * 0.45}s` }"></span>
      </div>

      <section class="node" :class="state?.kernelRunning ? 'ok' : 'bad'">
        <div class="icon-tile">
          <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <path d="m12 3 8 4.5v9L12 21l-8-4.5v-9L12 3Z" />
            <path d="m12 3 8 4.5-8 4.5-8-4.5 8-4.5Z" />
            <path d="m4 7.5 8 4.5 8-4.5M12 12v9" />
          </svg>
          <span class="pulse" v-if="state?.kernelRunning"></span>
        </div>
        <div class="node-body">
          <h3>{{ t("connection.kernel") }}</h3>
          <p class="status">{{ state?.kernelRunning ? t("connection.running") : t("connection.stopped") }}</p>
          <p v-if="state?.kernelLastExit !== null && state?.kernelLastExit !== undefined" class="muted">
            {{ t("connection.lastExit") }}: {{ state?.kernelLastExit }}
          </p>
        </div>
      </section>
      <div class="flow" :class="hasDown ? 'active to-local' : ''" :style="{ '--dur': durDown }">
        <span class="flow-label">{{ t("status.download") }}</span>
        <span class="fdot" v-for="i in 3" :key="i" :style="{ animationDelay: `${i * 0.45}s` }"></span>
      </div>

      <section class="node" :class="state?.server?.latencyMs ? 'ok' : 'unknown'">
        <div class="icon-tile">
          <svg viewBox="0 0 24 24" width="26" height="26" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="4" width="18" height="6" rx="2" />
            <rect x="3" y="14" width="18" height="6" rx="2" />
            <path d="M7 7h.01M7 17h.01" />
          </svg>
          <span class="pulse" v-if="state?.server?.latencyMs"></span>
        </div>
        <div class="node-body">
          <h3>{{ t("connection.server") }}</h3>
          <template v-if="state?.server">
            <p class="status server-name">{{ state.server.name }}</p>
            <p class="muted">{{ state.server.host }}:{{ state.server.port }}</p>
            <span class="latency-pill" :class="state.server.latencyMs ? 'ok' : ''">
              <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <circle cx="12" cy="12" r="9" />
                <path d="M12 7v5l3 3" />
              </svg>
              {{ state.server.latencyMs ?? "—" }}ms
            </span>
          </template>
          <p v-else class="muted">{{ t("connection.noServer") }}</p>
        </div>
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
.traffic span { display: inline-flex; align-items: center; gap: 5px; }
.t-up { color: #30d158; }
.t-down { color: var(--accent); }
.diagram {
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 30px 24px;
  background: var(--surface);
  backdrop-filter: blur(var(--blur)) saturate(1.5);
  -webkit-backdrop-filter: blur(var(--blur)) saturate(1.5);
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow);
  position: relative;
  overflow: hidden;
  background-image:
    radial-gradient(ellipse 70% 60% at 15% 20%, var(--accent-soft), transparent 60%),
    radial-gradient(ellipse 60% 55% at 85% 80%, rgba(88, 86, 214, 0.12), transparent 55%),
    radial-gradient(rgba(120, 120, 128, 0.14) 1px, transparent 1px);
  background-size: auto, auto, 18px 18px;
}
.diagram::before {
  content: "";
  position: absolute;
  inset: 0;
  pointer-events: none;
  background: linear-gradient(120deg, transparent 30%, rgba(255, 255, 255, 0.08) 48%, transparent 60%);
}
.node {
  flex: 1;
  position: relative;
  display: flex;
  align-items: flex-start;
  gap: 14px;
  padding: 18px;
  border-radius: var(--radius-md);
  background: var(--bg-accent);
  border: 1px solid var(--border);
  transition: border-color 0.3s ease, transform 0.3s ease, box-shadow 0.3s ease;
  animation: node-in 0.45s cubic-bezier(0.22, 1, 0.36, 1) both;
}
.node:nth-child(1) { animation-delay: 0.05s; }
.node:nth-child(3) { animation-delay: 0.15s; }
.node:nth-child(5) { animation-delay: 0.25s; }
.node:hover { transform: translateY(-2px); }
.icon-tile {
  position: relative;
  flex-shrink: 0;
  width: 52px;
  height: 52px;
  border-radius: 15px;
  display: grid;
  place-items: center;
  color: #98989d;
  background: var(--surface);
  border: 1px solid var(--border);
  backdrop-filter: blur(12px) saturate(1.4);
  -webkit-backdrop-filter: blur(12px) saturate(1.4);
  transition: color 0.3s ease, box-shadow 0.3s ease, border-color 0.3s ease;
}
.node-body { min-width: 0; flex: 1; }
.node h3 { margin: 0 0 6px; font-size: 16px; font-weight: 600; }
.node p { margin: 2px 0; font-size: 14px; }
.node .status { font-weight: 500; }
.node .muted { color: var(--text-secondary); font-size: 13px; }
.server-name {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.node.ok { border-color: rgba(48, 209, 88, 0.45); }
.node.ok .icon-tile {
  color: #30d158;
  border-color: rgba(48, 209, 88, 0.35);
  box-shadow: 0 0 0 1px rgba(48, 209, 88, 0.12), 0 4px 18px rgba(48, 209, 88, 0.18);
}
.node.bad { border-color: rgba(255, 69, 58, 0.45); }
.node.bad .icon-tile {
  color: #ff453a;
  border-color: rgba(255, 69, 58, 0.35);
  box-shadow: 0 0 0 1px rgba(255, 69, 58, 0.12), 0 4px 18px rgba(255, 69, 58, 0.16);
}
.pulse {
  position: absolute;
  inset: -5px;
  border-radius: 18px;
  border: 1.5px solid currentColor;
  opacity: 0;
  animation: pulse-ring 2.2s cubic-bezier(0.22, 1, 0.36, 1) infinite;
  pointer-events: none;
}
.verdict.yes { color: #30d158; }
.verdict.no { color: #ff453a; }
.latency-pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  margin-top: 6px;
  padding: 2px 9px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 500;
  color: var(--text-secondary);
  background: var(--surface);
  border: 1px solid var(--border);
}
.latency-pill.ok { color: #30d158; border-color: rgba(48, 209, 88, 0.35); }
.flow {
  width: 76px;
  height: 26px;
  position: relative;
  overflow: hidden;
  flex-shrink: 0;
  display: flex;
  align-items: center;
}
.flow::before {
  content: "";
  position: absolute;
  left: 0;
  right: 0;
  top: 50%;
  height: 3px;
  transform: translateY(-50%);
  border-radius: 2px;
  background: var(--border);
  transition: background 0.3s ease;
}
.flow.active::before {
  background: linear-gradient(90deg, transparent, rgba(120, 120, 128, 0.35), transparent);
}
.flow-label {
  position: absolute;
  top: -4px;
  left: 50%;
  transform: translateX(-50%);
  font-size: 11px;
  color: var(--text-secondary);
  white-space: nowrap;
}
.fdot {
  position: absolute;
  top: 50%;
  left: 0;
  width: 9px;
  height: 9px;
  margin-top: -4.5px;
  border-radius: 50%;
  background: var(--accent);
  box-shadow: 0 0 10px 2px var(--accent-soft);
  opacity: 0;
  animation: flow-dot var(--dur, 1.4s) linear infinite;
}
.flow.to-server .fdot { animation-direction: normal; }
.flow.to-local .fdot { animation-direction: reverse; }
.flow.active .fdot { opacity: 1; }
@keyframes flow-dot {
  0% { transform: translateX(-12px); opacity: 0; }
  12% { opacity: 1; }
  88% { opacity: 1; }
  100% { transform: translateX(92px); opacity: 0; }
}
@keyframes pulse-ring {
  0% { opacity: 0.7; transform: scale(0.92); }
  70%, 100% { opacity: 0; transform: scale(1.25); }
}
@keyframes node-in {
  from { opacity: 0; transform: translateY(10px); }
  to { opacity: 1; transform: translateY(0); }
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
  .fdot, .pulse, .node { animation: none !important; }
  .node { transition: none; }
}
</style>
