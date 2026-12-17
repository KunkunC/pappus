<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref } from "vue";
import { useI18n } from "vue-i18n";
import Icon from "./Icon.vue";
defineProps<{ title: string; busy?: boolean }>();
const emit = defineEmits<{ close: [] }>();
const { t } = useI18n();
const dialog = ref<HTMLDialogElement>();
onMounted(() => {
  const el = dialog.value!;
  if (el.showModal) el.showModal();
  else el.open = true;
  el.querySelector<HTMLElement>("[autofocus]")?.focus();
});
onBeforeUnmount(() => dialog.value?.close?.());
</script>
<template>
  <dialog
    ref="dialog"
    :aria-label="title"
    @cancel.prevent="!busy && emit('close')"
    @click.self="!busy && emit('close')"
  >
    <section class="sheet">
      <header>
        <h2>{{ title }}</h2>
        <button
          type="button"
          class="icon"
          :aria-label="t('qr.close')"
          :disabled="busy"
          @click="emit('close')"
        >
          <Icon name="close" />
        </button>
      </header>
      <slot />
    </section>
  </dialog>
</template>
