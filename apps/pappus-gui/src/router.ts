import { createRouter, createWebHashHistory } from "vue-router";
import ServersView from "./views/ServersView.vue";
import SubscriptionsView from "./views/SubscriptionsView.vue";
import LogsView from "./views/LogsView.vue";
import SettingsView from "./views/SettingsView.vue";
import ConnectionView from "./views/ConnectionView.vue";

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/servers" },
    { path: "/servers", component: ServersView },
    { path: "/subscriptions", component: SubscriptionsView },
    { path: "/logs", component: LogsView },
    { path: "/settings", component: SettingsView },
    { path: "/connection", component: ConnectionView },
  ],
});
