import { createI18n } from "vue-i18n";
import zh from "./zh-CN";
import en from "./en";

function initialLocale(): string {
  try {
    const saved = localStorage.getItem("pappus-locale");
    if (saved) return saved;
  } catch {
    // localStorage may be unavailable in some test/embed environments.
  }
  return "zh-CN";
}

export const i18n = createI18n({
  legacy: false,
  locale: initialLocale(),
  fallbackLocale: "en",
  messages: { "zh-CN": zh, en },
});
