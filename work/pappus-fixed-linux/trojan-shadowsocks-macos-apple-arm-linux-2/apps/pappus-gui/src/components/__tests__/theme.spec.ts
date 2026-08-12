import { describe, expect, it } from "vitest";
import { resolveTheme } from "../../theme";

describe("resolveTheme", () => {
  it("跟随系统时按系统偏好解析", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });
  it("手动选择时锁定", () => {
    expect(resolveTheme("dark", false)).toBe("dark");
    expect(resolveTheme("light", true)).toBe("light");
  });
});
