import { describe, expect, it } from "vitest";
import { initialLocale } from "./i18n";
import { en, resolveLocale, translate, zhCN } from "./translations";
import { validateApp, validateProfile } from "./validation";

describe("locale selection", () => {
  it("uses simplified Chinese for Chinese macOS locales", () => {
    expect(resolveLocale("zh-CN")).toBe("zh-CN");
    expect(resolveLocale("zh-Hans-CN")).toBe("zh-CN");
    expect(resolveLocale("en-US")).toBe("en");
  });
  it("preserves an explicitly selected language after restart", () => {
    expect(initialLocale("zh-CN", "en")).toBe("en");
    expect(initialLocale("en-US", "zh-CN")).toBe("zh-CN");
    expect(initialLocale("zh-CN", "unexpected")).toBe("zh-CN");
  });
});

describe("translations", () => {
  it("provides every UI key in both languages", () => {
    expect(Object.keys(zhCN).sort()).toEqual(Object.keys(en).sort());
  });
  it("substitutes dynamic names and process IDs without changing values", () => {
    expect(translate("zh-CN", "apps.launchedDetail", { pid: 142 })).toContain("142");
    expect(translate("en", "apps.editNamed", { name: "Chrome" })).toBe("Edit Chrome");
  });
  it("switches the same UI key between locales", () => {
    expect(translate("zh-CN", "apps.add")).toBe("添加应用");
    expect(translate("en", "apps.add")).toBe("Add application");
  });
  it("shows the approved poetic theme names in both languages", () => {
    expect(translate("zh-CN", "theme.rose")).toBe("玫瑰轻语");
    expect(translate("en", "theme.rose")).toBe("Rose Whisper");
    expect(translate("zh-CN", "theme.parasol")).toBe("晴光漫野");
    expect(translate("en", "theme.parasol")).toBe("Fields of Light");
    expect(translate("zh-CN", "theme.dark")).toBe("月下墨影");
    expect(translate("en", "theme.dark")).toBe("Moonlit Ink");
  });
  it("gives validation failures as keys that exist in both languages", () => {
    const profile = { id: "p", name: "Local", scheme: "http", host: "127.0.0.1", port: 7890, bypass: [] } as const;
    const app = { id: "a", name: "Chrome", appPath: "/Applications/Chrome.app", profileId: "p", mode: "chromium" } as const;
    expect(validateProfile({ ...profile, bypass: [], host: "127.0.0.1:7890" })).toBe("validation.profileHost");
    expect(validateApp({ ...app, profileId: "" })).toBe("validation.appProfile");
    expect(translate("zh-CN", "validation.appProfile")).toBe("请选择代理配置。");
  });
});
