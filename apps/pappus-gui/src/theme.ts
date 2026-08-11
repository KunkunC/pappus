export type ThemeSetting = "system" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";

export function resolveTheme(setting: ThemeSetting, systemDark: boolean): ResolvedTheme {
  return setting === "system" ? (systemDark ? "dark" : "light") : setting;
}

export function systemPrefersDark(): boolean {
  return (
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches
  );
}

export function applyTheme(setting: ThemeSetting) {
  document.documentElement.dataset.theme = resolveTheme(setting, systemPrefersDark());
}

export function watchSystemTheme(setting: ThemeSetting, onChange: () => void): () => void {
  if (typeof window.matchMedia !== "function") {
    return () => {};
  }
  const mq = window.matchMedia("(prefers-color-scheme: dark)");
  const handler = () => {
    if (setting === "system") {
      applyTheme(setting);
    }
    onChange();
  };
  mq.addEventListener("change", handler);
  return () => mq.removeEventListener("change", handler);
}
