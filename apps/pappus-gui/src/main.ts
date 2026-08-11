import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import { router } from "./router";
import { i18n } from "./i18n";
import { applyTheme } from "./theme";

applyTheme(
  (localStorage.getItem("pappus-theme") as "system" | "light" | "dark") ?? "system"
);
createApp(App).use(createPinia()).use(router).use(i18n).mount("#app");
