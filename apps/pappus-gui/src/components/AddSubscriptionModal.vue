<script setup lang="ts">
import { reactive } from "vue";
import { useI18n } from "vue-i18n";

const props = defineProps<{ open: boolean }>();
const emit = defineEmits<{
  save: [payload: { name: string; url: string }];
  close: [];
}>();
const { t } = useI18n();
const form = reactive({ name: "", url: "" });
const errors = reactive<Record<string, string>>({});

function validate(): boolean {
  Object.keys(errors).forEach((k) => delete errors[k]);
  if (!form.name.trim()) errors.name = "required";
  if (!form.url.trim()) errors.url = "required";
  return Object.keys(errors).length === 0;
}

function submit() {
  if (!validate()) return;
  emit("save", { name: form.name.trim(), url: form.url.trim() });
  form.name = "";
  form.url = "";
}
</script>

<template>
  <div v-if="props.open" class="overlay">
    <form class="modal" @submit.prevent="submit">
      <h2>{{ t("subscriptions.add") }}</h2>
      <label>
        {{ t("subscriptions.name") }}
        <input id="name" v-model="form.name" />
        <span v-if="errors.name">{{ t("subscriptions.required") }}</span>
      </label>
      <label>
        {{ t("subscriptions.url") }}
        <input id="url" v-model="form.url" />
        <span v-if="errors.url">{{ t("subscriptions.required") }}</span>
      </label>
      <div class="actions">
        <button type="button" @click="emit('close')">{{ t("subscriptions.cancel") }}</button>
        <button type="submit">{{ t("subscriptions.save") }}</button>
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
