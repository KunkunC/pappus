<script setup lang="ts">
import { ref, reactive, inject } from "vue";
import { routerKey } from "vue-router";
import { useI18n } from "vue-i18n";
import { useAppStore } from "../stores/app";
import { explain } from "../format";
import type { Server, Subscription } from "../api";
import AddSubscriptionModal from "../components/AddSubscriptionModal.vue";
import Confirm from "../components/Confirm.vue";
import Icon from "../components/Icon.vue";
import QrModal from "../components/QrModal.vue";
import SubItem from "../components/SubItem.vue";
const { t } = useI18n();
const store = useAppStore();
const props = defineProps<{ add?: boolean }>();
const router = inject(routerKey, undefined);
const open = ref(!!props.add);
if (open.value) router?.replace("/subscriptions");
const editing = ref<Subscription | null>(null);
const busy = ref(false),
  error = ref("");
const removing = ref<Subscription | null>(null),
  qr = ref<Server | null>(null);
const refreshing = reactive<Record<string, boolean>>({});
const messages = reactive<Record<string, string>>({});
async function add({ name, url }: { name: string; url: string }) {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    if (editing.value) {
      await store.editSubscription(editing.value.id, name, url);
      messages[editing.value.id] = t("ui.updated");
    } else {
      const source = await store.addSubscription(name, url);
      router?.push({ path: "/servers", query: { source } });
    }
    open.value = false;
  } catch (e) {
    error.value = explain(e);
  } finally {
    busy.value = false;
  }
}
async function refresh(id: string) {
  refreshing[id] = true;
  messages[id] = "";
  try {
    await store.refreshSubscription(id);
    messages[id] = t("ui.updated");
  } catch (e) {
    messages[id] = t("subscriptions.refreshFailed") + " · " + explain(e);
  } finally {
    refreshing[id] = false;
  }
}
async function remove() {
  if (!removing.value) return;
  busy.value = true;
  try {
    await store.removeSubscription(removing.value.id);
    removing.value = null;
  } catch (e) {
    error.value = explain(e);
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <div class="page">
    <div class="page-head" data-tauri-drag-region>
      <h1 data-tauri-drag-region>{{ t("subscriptions.title") }}</h1>
      <button
        class="primary"
        @click="
          error = '';
          editing = null;
          open = true;
        "
      >
        <Icon name="plus" />{{ t("subscriptions.add") }}
      </button>
    </div>
    <div class="scroll stack">
      <div v-if="!store.subscriptions.length && !store.loading" class="glass empty">
        <div class="tile"><Icon name="subscriptions" :size="29" /></div>
        <h2>{{ t("subscriptions.empty") }}</h2>
        <p>{{ t("ui.formats") }}</p>
        <button
          @click="
            error = '';
            editing = null;
            open = true;
          "
        >
          <Icon name="link" />{{ t("ui.import") }}
        </button>
      </div>
      <ul v-else class="stack">
        <SubItem
          v-for="sub in [...store.subscriptions].reverse()"
          :key="sub.id"
          :subscription="sub"
          :message="messages[sub.id]"
          :refreshing="refreshing[sub.id]"
          @refresh="refresh"
          @edit="
            error = '';
            editing = sub;
            open = true;
          "
          @remove="
            error = '';
            removing = sub;
          "
          @qr="qr = $event"
        />
      </ul>
      <button class="text subtle" @click="$router.push('/settings')">
        <Icon name="clock" :size="15" />{{
          store.settings?.subscriptionsAutoRefreshHours
            ? t("ui.every", { n: store.settings.subscriptionsAutoRefreshHours })
            : t("ui.autoOff")
        }}<Icon name="chevron" :size="14" />
      </button>
    </div>
    <AddSubscriptionModal
      v-if="open"
      open
      :editing="editing"
      :busy="busy"
      :error="error"
      @close="open = false"
      @save="add"
    />
    <Confirm
      v-if="removing"
      :title="t('ui.deleteSub')"
      :message="t('ui.deleteSubHint', { name: removing.name, n: removing.nodes.length })"
      :action="t('subscriptions.delete')"
      :busy="busy"
      :error="error"
      @close="removing = null"
      @confirm="remove"
    />
    <QrModal v-if="qr" open :server="qr" @close="qr = null" />
  </div>
</template>
