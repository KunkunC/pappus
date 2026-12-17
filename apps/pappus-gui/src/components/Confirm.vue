<script setup lang="ts">
import { useI18n } from "vue-i18n";
import Sheet from "./Sheet.vue";
defineProps<{ title: string; message: string; action: string; busy?: boolean; error?: string }>();
const emit = defineEmits<{ confirm: []; close: [] }>();
const { t } = useI18n();
</script>
<template>
  <Sheet class="compact" :title="title" :busy="busy" @close="emit('close')">
    <p class="hint">{{ message }}</p>
    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <div class="actions">
      <button autofocus :disabled="busy" @click="emit('close')">{{ t("servers.cancel") }}</button>
      <button class="destructive" :disabled="busy" @click="emit('confirm')">{{ action }}</button>
    </div>
  </Sheet>
</template>
