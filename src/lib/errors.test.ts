import { describe, expect, it } from "vitest";
import codes from "./fixtures/errorCodes.json";
import { describeError, ERROR_MESSAGES } from "./errors";
import { NativeBridgeUnavailableError } from "./nativeBridge";
import { en, translate, zhCN, type Locale, type MessageKey } from "./translations";

const t = (locale: Locale) => (key: MessageKey, values?: Record<string, string | number>) => translate(locale, key, values);

describe("native error messages", () => {
  it("covers exactly the codes that Rust can send", () => {
    expect(Object.keys(ERROR_MESSAGES).sort()).toEqual([...codes].sort());
  });
  it.each(codes)("explains %s in both languages", (code) => {
    const chinese = describeError({ code, detail: null }, t("zh-CN"));
    const english = describeError({ code, detail: null }, t("en"));
    expect(chinese.message).toMatch(/[\u4e00-\u9fff]/);
    expect(english.message).not.toMatch(/[\u4e00-\u9fff]/);
    expect(chinese.detail).toBeNull();
  });
  it("keeps technical text apart from the message", () => {
    const error = { code: "settingsDamaged", detail: "EOF at line 1", path: "/config/state.json" };
    expect(describeError(error, t("zh-CN"))).toEqual({ message: zhCN["error.settingsDamaged"], detail: "EOF at line 1", path: "/config/state.json" });
  });
  it.each([
    ["a plugin's text", "dialog.open not allowed", "dialog.open not allowed"],
    ["an Error", new Error("boom"), "boom"],
    ["an unknown code", { code: "toString", detail: "x" }, '{"code":"toString","detail":"x"}'],
  ])("wraps %s in a translated general message", (_, error, detail) => {
    expect(describeError(error, t("zh-CN"))).toEqual({ message: zhCN["error.unknown"], detail, path: null });
    expect(describeError(error, t("en")).message).toBe(en["error.unknown"]);
  });
  it("points to the desktop window when the native bridge is missing", () => {
    expect(describeError(new NativeBridgeUnavailableError(), t("zh-CN"))).toEqual({ message: zhCN["status.runtimeHint"], detail: null, path: null });
  });
  it("never advises weakening security or going around the proxy", () => {
    for (const locale of ["en", "zh-CN"] as const) for (const key of Object.values(ERROR_MESSAGES)) {
      expect(translate(locale, key)).not.toMatch(/xattr|spctl|sudo|disable|关闭 Gatekeeper|without (a|the) proxy/i);
    }
  });
});
