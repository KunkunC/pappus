import { createRouter, createWebHashHistory } from "vue-router";
import ServersView from "./views/ServersView.vue";
import LogsView from "./views/LogsView.vue";

export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/servers" },
    { path: "/servers", component: ServersView },
    { path: "/logs", component: LogsView },
  ],
});
