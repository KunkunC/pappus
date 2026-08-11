import { describe, expect, it } from "vitest";
import zh from "./zh-CN";
import en from "./en";

function flatten(obj: Record<string, unknown>, prefix = ""): string[] {
  return Object.entries(obj).flatMap(([k, v]) =>
    typeof v === "string"
      ? [`${prefix}${k}`]
      : flatten(v as Record<string, unknown>, `${prefix}${k}.`)
  );
}

describe("i18n key parity", () => {
  it("zh 与 en 的 key 集合一致", () => {
    const z = flatten(zh).sort();
    const e = flatten(en).sort();
    expect(z).toEqual(e);
  });
});
