<script setup lang="ts">
import { ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { api, type Server } from "../api";

const props = defineProps<{ open: boolean; server: Server | null }>();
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
  <div v-if="open" class="modal-overlay">
    <div class="modal">
      <h2>{{ t("qr.title") }}</h2>
      <img v-if="qrData" class="qr" :src="qrData" alt="QR" />
      <video v-if="scanning" ref="video" class="cam" muted playsinline></video>
      <p v-if="error" class="error">{{ error }}</p>
      <div class="actions">
        <button @click="scanning ? stopCamera() : startCamera()">
          {{ scanning ? t("qr.stop") : t("qr.scan") }}
        </button>
        <label class="file">
          {{ t("qr.import") }}
          <input type="file" accept="image/*" @change="onFile" />
        </label>
        <button @click="emit('close')">{{ t("qr.close") }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.modal {
  align-items: center;
  width: 420px;
  background: var(--surface-strong);
}
.qr {
  width: 240px;
  height: 240px;
  image-rendering: pixelated;
  border-radius: var(--radius-md);
  border: 1px solid var(--border);
}
.cam {
  width: 320px;
  height: 240px;
  border-radius: var(--radius-md);
  background: #000;
  object-fit: cover;
}
.error { color: #c00; font-size: 12px; }
.actions { display: flex; gap: 8px; align-items: center; }
.actions button, .file {
  padding: 6px 12px;
  border-radius: var(--radius-sm);
  background: var(--bg-accent);
  color: var(--text);
  font-size: 13px;
  cursor: pointer;
  transition: background var(--transition);
}
.actions button:hover, .file:hover { background: var(--accent-soft); color: var(--accent); }
.file input { display: none; }
</style>
