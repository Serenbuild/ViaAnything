// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { I18nProvider } from "@/lib/i18n";
import type { ProxyProfile } from "@/lib/models";
import { AppEditor } from "./AppEditor";

const profile: ProxyProfile = { id: "p", name: "Local", scheme: "http", host: "127.0.0.1", port: 7890, bypass: [] };
const editor = (profiles: ProxyProfile[], open = true) => <I18nProvider><AppEditor open={open} profiles={profiles} onOpenChange={() => {}} onSave={async () => {}}/></I18nProvider>;

afterEach(() => { cleanup(); vi.unstubAllGlobals(); localStorage.clear(); });

it("keeps what was typed when the list of proxies changes, and starts empty when opened again", async () => {
  localStorage.setItem("viaanything.locale", "en");
  // Radix measures radio buttons; jsdom has no layout.
  vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
  const { rerender } = render(editor([profile]));
  const name = () => screen.getByLabelText<HTMLInputElement>("DISPLAY NAME");
  await userEvent.type(name(), "Slack");
  rerender(editor([profile, { ...profile, id: "q" }]));
  expect(name().value).toBe("Slack");
  rerender(editor([profile], false));
  rerender(editor([profile]));
  expect(name().value).toBe("");
});
