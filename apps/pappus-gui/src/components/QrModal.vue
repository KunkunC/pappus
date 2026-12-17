<script setup lang="ts">
import { nextTick, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { api, type Server } from "../api";
import Icon from "./Icon.vue";
import Sheet from "./Sheet.vue";
const props = defineProps<{ open: boolean; server: Server | null; embedded?: boolean }>();
const emit = defineEmits<{ close: []; imported: [server: Server] }>();
const { t } = useI18n();
const qr = ref(""),
  scanning = ref(false),
  error = ref(""),
  video = ref<HTMLVideoElement>(),
  file = ref<HTMLInputElement>();
let stream: MediaStream | undefined,
  timer: ReturnType<typeof setTimeout>,
  revision = 0;
function stop() {
  revision++;
  clearTimeout(timer);
  stream?.getTracks().forEach((track) => track.stop());
  stream = undefined;
  scanning.value = false;
}
onUnmounted(stop);
watch(
  () => [props.open, props.server?.id],
  async () => {
    stop();
    qr.value = "";
    error.value = "";
    if (!props.open || !props.server) return;
    const seq = revision;
    try {
      const value = await api.generateQrcode(props.server.id);
      if (seq === revision) qr.value = value;
    } catch {
      error.value = t("ui.qrFailed");
    }
  },
  { immediate: true },
);

async function capture(seq: number) {
  const v = video.value;
  if (seq !== revision || !v) return;
  const canvas = document.createElement("canvas");
  canvas.width = 640;
  canvas.height = (640 * (v.videoHeight || 480)) / (v.videoWidth || 640);
  try {
    canvas.getContext("2d")?.drawImage(v, 0, 0, 640, canvas.height);
    const result = await api.captureQrcode(canvas.toDataURL("image/png"));
    if (seq === revision) {
      stop();
      emit("imported", result);
    }
  } catch {
    if (seq === revision) timer = setTimeout(() => capture(seq), 1000);
  }
}
async function start() {
  error.value = "";
  scanning.value = true;
  const seq = ++revision;
  try {
    const source = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment" } });
    if (seq !== revision) {
      source.getTracks().forEach((track) => track.stop());
      return;
    }
    stream = source;
    await nextTick();
    if (!video.value || seq !== revision) return;
    video.value.srcObject = source;
    await video.value.play();
    capture(seq);
  } catch {
    if (seq === revision) {
      stop();
      error.value = t("qr.cameraError");
    }
  }
}
async function read() {
  const input = file.value;
  const image = input?.files?.[0];
  if (!input || !image) return;
  input.value = "";
  stop();
  error.value = "";
  const seq = revision;
  try {
    const data = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result));
      reader.onerror = reject;
      reader.readAsDataURL(image);
    });
    const result = await api.decodeQrcodeImage(data);
    if (seq === revision) emit("imported", result);
  } catch {
    error.value = t("qr.decodeError");
  }
}
</script>
<template>
  <component
    v-if="open"
    :is="embedded ? 'div' : Sheet"
    :title="server?.name || t('qr.title')"
    @close="emit('close')"
  >
    <div class="stage">
      <img v-if="qr" :src="qr" :alt="t('qr.title')" />
      <video v-else-if="scanning" ref="video" muted playsinline />
      <template v-else
        ><Icon name="qr" :size="42" />
        <p>{{ server ? t("ui.working") : t("qr.scanHint") }}</p></template
      >
    </div>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
    <p v-if="server" class="hint">{{ t("ui.private") }}</p>
    <div class="actions">
      <template v-if="!server">
        <button type="button" @click="scanning ? stop() : start()">
          {{ scanning ? t("qr.stop") : t("qr.scan") }}
        </button>
        <button type="button" class="primary" @click="file?.click()">{{ t("qr.import") }}</button>
        <input ref="file" type="file" hidden accept="image/*" @change="read" />
      </template>
      <button type="button" v-if="!embedded" @click="emit('close')">{{ t("qr.close") }}</button>
    </div>
  </component>
</template>
<style scoped>
.stage + .actions {
  margin-top: 14px;
}
.stage {
  display: flex;
  align-items: center;
  justify-content: center;
  flex-direction: column;
  gap: 12px;
  text-align: center;
  padding: 14px;
  min-height: 200px;
  border-radius: 18px;
  background: var(--field);
  color: var(--muted);
}
.stage :is(img, video) {
  max-width: 100%;
  max-height: 46vh;
  object-fit: contain;
  border-radius: 10px;
}
.stage img {
  image-rendering: pixelated;
}
</style>
