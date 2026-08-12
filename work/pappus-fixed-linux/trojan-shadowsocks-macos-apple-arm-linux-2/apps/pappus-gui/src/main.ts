import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import { router } from "./router";
import { i18n } from "./i18n";
import { applyTheme } from "./theme";
import "./styles/theme.css";

const savedTheme =
  typeof localStorage !== "undefined"
    ? (localStorage.getItem("pappus-theme") as "system" | "light" | "dark" | null)
    : null;
applyTheme(savedTheme ?? "system");
createApp(App).use(createPinia()).use(router).use(i18n).mount("#app");
