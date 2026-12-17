import { i18n } from "./i18n";
export function bytes(value: number) {
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  const n = Math.min(units.length - 1, Math.floor(Math.log2(Math.max(1, value)) / 10));
  return (value / 1024 ** n).toFixed(n === 0 ? 0 : 1) + " " + units[n];
}
export function date(seconds: string | number, time = true) {
  const d = new Date(Number(seconds) * 1000);
  if (!Number.isFinite(d.valueOf())) return "—";
  return new Intl.DateTimeFormat(i18n.global.locale.value, {
    month: "short",
    day: "numeric",
    year: "numeric",
    ...(time ? { hour: "2-digit", minute: "2-digit" } : {}),
  }).format(d);
}
export function explain(error: unknown) {
  const message = String(error);
  const keys: Record<string, string> = {
    "no supported nodes": "unsupported",
    "subscription timeout": "timeout",
    "subscription download failed": "network",
    "invalid subscription URL": "invalidUrl",
    "active node removed": "inUse",
    "duplicate subscription": "duplicate",
    "invalid PAC rule": "badRules",
    "subscription exceeds 8 MiB": "large",
    "no server selected": "selectFirst",
  };
  if (keys[message]) return i18n.global.t("ui." + keys[message]);
  if (message.includes("child exited")) return i18n.global.t("ui.startFailed");
  return message.replace(/https?:\/\/\S+/g, "…");
}
