<script setup lang="ts">
import { ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { api, type Server } from "../api";

const props = defineProps<{
  open: boolean;
  server: Server | null;
  embedded?: boolean;
}>();
const emit = defineEmits<{ close: []; imported: [server: Server] }>();
const { t } = useI18n();
const qrData = ref("");
const scanning = ref(false);
const error = ref("");
const video = ref<HTMLVideoElement | null>(null);
let stream: MediaStream | null = null;
let timer: ReturnType<typeof setInterval> | undefined;

watch(
  () => [props.open, props.server] as const,
  async () => {
    if (!props.open) {
      stopCamera();
      return;
    }
    if (!props.server) return;
    try {
      qrData.value = await api.generateQrcode(props.server.id);
    } catch {
      qrData.value = "";
    }
  },
  { immediate: true }
);

async function startCamera() {
  try {
    stream = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: "environment" },
    });
    if (video.value) {
      video.value.srcObject = stream;
      await video.value.play();
    }
    scanning.value = true;
    error.value = "";
    timer = setInterval(captureFrame, 1200);
  } catch {
    error.value = t("qr.cameraError");
  }
}

async function captureFrame() {
  const v = video.value;
  if (!v) return;
  const canvas = document.createElement("canvas");
  canvas.width = 640;
  canvas.height = 480;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.drawImage(v, 0, 0, 640, 480);
  try {
    const server = await api.captureQrcode(canvas.toDataURL("image/png"));
    stopCamera();
    emit("imported", server);
  } catch {
    // 继续扫下一帧
  }
}

function stopCamera() {
  scanning.value = false;
  if (timer) clearInterval(timer);
  timer = undefined;
  stream?.getTracks().forEach((tr) => tr.stop());
  stream = null;
}

async function onFile(e: Event) {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  try {
    const b64 = await fileToBase64(file);
    const server = await api.decodeQrcodeImage(b64);
    emit("imported", server);
  } catch {
    error.value = t("qr.decodeError");
  }
}

function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as string);
    reader.onerror = reject;
    reader.readAsDataURL(file);
  });
}
</script>

<template>
  <div v-if="open" :class="props.embedded ? 'embed' : 'modal-overlay'">
    <div class="qr-modal" :class="{ 'is-embedded': props.embedded }">
      <div class="qr-head">
        <h2>{{ t("qr.title") }}</h2>
        <span class="qr-badge">{{ props.server ? t("qr.show") : t("qr.scan") }}</span>
      </div>
      <div class="qr-stage">
        <img v-if="qrData" class="qr" :src="qrData" alt="QR" />
        <video v-else-if="scanning" ref="video" class="cam" muted playsinline></video>
        <div v-else class="qr-placeholder">
          <svg viewBox="0 0 24 24" width="42" height="42" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">
            <rect x="3" y="3" width="7" height="7" rx="1.5" />
            <rect x="14" y="3" width="7" height="7" rx="1.5" />
            <rect x="3" y="14" width="7" height="7" rx="1.5" />
            <path d="M14 14h3v3h-3zM18 17h3v4h-3zM14 20h1M17 20h4" />
          </svg>
          <p>{{ props.server ? t("qr.scanHint") : t("qr.ready") }}</p>
        </div>
      </div>
      <p v-if="error" class="error">{{ error }}</p>
      <div class="actions">
        <button type="button" class="btn-ghost" @click="scanning ? stopCamera() : startCamera()">
          {{ scanning ? t("qr.stop") : t("qr.scan") }}
        </button>
        <label class="file">
          {{ t("qr.import") }}
          <input type="file" accept="image/*" @change="onFile" />
        </label>
        <button type="button" class="btn-ghost" @click="emit('close')">{{ t("qr.close") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.qr-modal {
  width: 420px;
  max-width: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12px;
  padding: 20px;
  border-radius: var(--radius-lg);
  background: var(--surface-strong);
  backdrop-filter: blur(var(--blur)) saturate(1.8);
  -webkit-backdrop-filter: blur(var(--blur)) saturate(1.8);
  border: 1px solid var(--border);
  box-shadow: var(--shadow);
}
.qr-modal.is-embedded {
  width: 100%;
  padding: 12px 14px;
  border-radius: var(--radius-md);
  box-shadow: none;
  gap: 10px;
  animation: none;
}
.qr-head {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.qr-head h2 { margin: 0; font-size: 17px; font-weight: 600; }
.qr-badge {
  font-size: 12px;
  font-weight: 500;
  color: var(--accent);
  background: var(--accent-soft);
  padding: 3px 10px;
  border-radius: 999px;
}
.qr-stage {
  width: 100%;
  display: grid;
  place-items: center;
  min-height: 220px;
  border-radius: var(--radius-md);
  border: 1px dashed var(--border);
  background: var(--bg-accent);
  overflow: hidden;
}
.qr {
  width: 200px;
  height: 200px;
  image-rendering: pixelated;
  border-radius: var(--radius-sm);
  padding: 12px;
  background: #fff;
}
.qr-modal.is-embedded .qr { width: 168px; height: 168px; }
.cam {
  width: 100%;
  height: 220px;
  background: #000;
  object-fit: cover;
}
.qr-modal.is-embedded .cam { height: 176px; }
.qr-modal.is-embedded .qr-stage { min-height: 176px; }
.qr-placeholder {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  color: var(--text-secondary);
  padding: 20px;
}
.qr-placeholder p { margin: 0; font-size: 13px; }
.error { color: #c00; font-size: 12px; }
.actions { display: flex; gap: 8px; align-items: center; justify-content: flex-end; width: 100%; }
.actions button, .file {
  min-height: 38px;
  padding: 0 18px;
  border-radius: var(--radius-md);
  background: var(--surface-strong);
  color: var(--text);
  font-size: 14px;
  font-weight: 500;
  border: 1px solid var(--border);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  cursor: pointer;
  transition: background 0.2s ease, color 0.2s ease, transform 0.12s ease;
}
.actions button:hover, .file:hover { background: var(--accent-soft); color: var(--accent); }
.actions button:active, .file:active { transform: scale(0.97); }
.actions .btn-ghost { background: var(--surface-strong); }
.actions button:first-child { margin-right: auto; }
.file input { display: none; }
</style>
