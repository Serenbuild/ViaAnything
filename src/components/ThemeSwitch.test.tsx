// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { I18nProvider } from "@/lib/i18n";
import { THEMES, ThemeProvider } from "@/lib/theme";
import { ThemeSwitch } from "./ThemeSwitch";

beforeEach(() => {
  localStorage.setItem("viaanything.locale", "zh-CN");
  // Radix scrolls to the selected item; jsdom has no layout.
  Element.prototype.scrollIntoView = vi.fn();
  Element.prototype.hasPointerCapture = vi.fn(() => false);
});
afterEach(() => { cleanup(); localStorage.clear(); });

const mount = () => render(<ThemeProvider><I18nProvider><ThemeSwitch/></I18nProvider></ThemeProvider>);
const trigger = () => screen.getByRole("combobox", { name: "外观主题" });

it("offers every theme under its name in both languages, with the current one selected", async () => {
  mount();
  await userEvent.click(trigger());
  const options = screen.getAllByRole("option");
  expect(options.map((option) => option.textContent)).toEqual(["玫瑰轻语Rose Whisper", "晴光漫野Fields of Light", "月下墨影Moonlit Ink"]);
  expect(options.map((option) => option.getAttribute("aria-selected"))).toEqual(["true", "false", "false"]);
  // Each option carries the colour mark of its theme.
  expect(options.map((option) => option.querySelector(".theme-swatch")?.className)).toEqual(THEMES.map((theme) => `theme-swatch theme-swatch-${theme}`));
});

it("applies and remembers the chosen theme", async () => {
  mount();
  await userEvent.click(trigger());
  await userEvent.click(screen.getByRole("option", { name: /晴光漫野/ }));
  expect(document.documentElement.dataset.theme).toBe("parasol");
  expect(localStorage.getItem("viaanything.theme")).toBe("parasol");
  expect(trigger().title).toBe("晴光漫野");
  cleanup();

  mount();
  expect(trigger().title).toBe("晴光漫野");
});
