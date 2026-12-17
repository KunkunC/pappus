<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import Sheet from "./Sheet.vue";
import Icon from "./Icon.vue";
import type { Subscription } from "../api";
const props = defineProps<{
  open: boolean;
  editing?: Subscription | null;
  busy?: boolean;
  error?: string;
}>();
const emit = defineEmits<{ save: [payload: { name: string; url: string }]; close: [] }>();
const { t } = useI18n();
const name = ref(props.editing?.name ?? ""),
  url = ref(""),
  visible = ref(false),
  invalid = ref(false);
function submit() {
  try {
    if (props.editing && !url.value.trim()) {
      emit("save", { name: name.value.trim(), url: "" });
      return;
    }
    const parsed = new URL(url.value.trim());
    if (!["http:", "https:"].includes(parsed.protocol)) throw Error();
    invalid.value = false;
    emit("save", { name: name.value.trim() || parsed.hostname, url: url.value.trim() });
  } catch {
    invalid.value = true;
  }
}
</script>
<template>
  <Sheet
    v-if="open"
    :title="t(editing ? 'ui.editSub' : 'subscriptions.add')"
    :busy="busy"
    @close="emit('close')"
  >
    <form @submit.prevent="submit">
      <p class="hint">{{ editing ? t("ui.editHint", { host: editing.url }) : t("ui.formats") }}</p>
      <label for="url">{{ t("subscriptions.url") }}</label>
      <div class="secret">
        <input
          id="url"
          v-model="url"
          :required="!editing"
          autofocus
          autocomplete="off"
          spellcheck="false"
          :disabled="busy"
          :type="visible ? 'text' : 'password'"
          placeholder="https://…"
          @input="invalid = false"
        />
        <button
          type="button"
          class="icon"
          :aria-label="t('ui.reveal')"
          :aria-pressed="visible"
          @click="visible = !visible"
        >
          <Icon :name="visible ? 'hidden' : 'eye'" />
        </button>
      </div>
      <label
        >{{ t("subscriptions.name")
        }}<input id="name" v-model="name" :disabled="busy" :placeholder="t('ui.autoName')"
      /></label>
      <p v-if="invalid || error" class="error" role="alert">
        {{ invalid ? t("ui.invalidUrl") : error }}
      </p>
      <div class="actions">
        <button type="button" :disabled="busy" @click="emit('close')">{{ t("servers.cancel") }}</button>
        <button type="submit" class="primary" :disabled="busy || (!editing && !url.trim())">
          <Icon :name="busy ? 'refresh' : editing ? 'check' : 'down'" :class="{ spin: busy }" />{{
            t(busy ? "ui.working" : editing ? "servers.save" : "ui.import")
          }}
        </button>
      </div>
    </form>
  </Sheet>
</template>
