// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import App from "./App";
import { I18nProvider } from "./lib/i18n";
import type { AppState } from "./lib/models";
import { ThemeProvider } from "./lib/theme";

const saved: AppState = {
  schemaVersion: 1,
  profiles: [
    { id: "p", name: "Local", scheme: "http", host: "127.0.0.1", port: 7890, bypass: ["localhost"] },
    { id: "q", name: "Spare", scheme: "http", host: "127.0.0.1", port: 1080, bypass: [] },
  ],
  apps: [{ id: "a", name: "Chrome", appPath: "/Applications/Google Chrome.app", profileId: "p", mode: "chromium" }],
};
const DAMAGED = "Settings are damaged; original file was preserved: EOF";

let state: AppState;
let loadFailure: string | null;
let confirmSpy: ReturnType<typeof vi.fn>;
const backend = vi.fn(async (command: string, args?: { id?: string }): Promise<unknown> => {
  switch (command) {
    case "load_state": if (loadFailure) throw loadFailure; return state;
    case "delete_app": return state = { ...state, apps: state.apps.filter((app) => app.id !== args?.id) };
    case "delete_profile": return state = { ...state, profiles: state.profiles.filter((profile) => profile.id !== args?.id) };
    case "reset_settings": loadFailure = null; return { state, backup: "/config/state.damaged-1.json" };
    default: return null;
  }
});
const sent = (command: string) => backend.mock.calls.filter(([name]) => name === command);

beforeEach(() => {
  state = structuredClone(saved);
  loadFailure = null;
  backend.mockClear();
  localStorage.setItem("viaanything.locale", "en");
  vi.stubGlobal("isTauri", true);
  vi.stubGlobal("__TAURI_INTERNALS__", { invoke: backend, metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } } });
  // What tauri-plugin-dialog does to every page: a Promise is always truthy.
  confirmSpy = vi.fn(async () => false);
  vi.stubGlobal("confirm", confirmSpy);
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); localStorage.clear(); });

const mount = () => render(<ThemeProvider><I18nProvider><App/></I18nProvider></ThemeProvider>);
const openProxies = () => userEvent.click(within(screen.getByRole("navigation", { name: "WORKSPACE" })).getByText("Proxy profiles"));

describe("removing saved entries", () => {
  it.each([
    { kind: "application", button: "Remove Chrome", name: "Chrome", confirm: "Remove", command: "delete_app", id: "a", open: async () => {} },
    { kind: "proxy profile", button: "Delete Spare", name: "Spare", confirm: "Delete", command: "delete_profile", id: "q", open: openProxies },
  ])("deletes the $kind only after the user confirms", async ({ button, name, confirm, command, id, open }) => {
    mount();
    await screen.findByText("Chrome");
    await open();

    await userEvent.click(screen.getByLabelText(button));
    let dialog = within(await screen.findByRole("alertdialog"));
    expect(sent(command)).toHaveLength(0);
    expect(document.activeElement).toBe(dialog.getByRole("button", { name: "Cancel" }));

    await userEvent.click(dialog.getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(sent(command)).toHaveLength(0);

    await userEvent.click(screen.getByLabelText(button));
    await screen.findByRole("alertdialog");
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(sent(command)).toHaveLength(0);
    expect(screen.getByText(name)).toBeTruthy();

    await userEvent.click(screen.getByLabelText(button));
    dialog = within(await screen.findByRole("alertdialog"));
    await userEvent.click(dialog.getByRole("button", { name: confirm }));
    await waitFor(() => expect(screen.queryByText(name)).toBeNull());
    expect(sent(command)).toEqual([[command, { id }, undefined]]);
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(confirmSpy).not.toHaveBeenCalled();
  });
});

describe("settings that cannot be loaded", () => {
  it("shows the reason and recovers with Retry once the file is repaired", async () => {
    loadFailure = DAMAGED;
    mount();
    expect((await screen.findByRole("alert")).textContent).toContain(DAMAGED);

    loadFailure = null;
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    await screen.findByText("Chrome");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(sent("reset_settings")).toHaveLength(0);
  });

  it("backs up and resets only after the user confirms", async () => {
    loadFailure = DAMAGED;
    mount();
    await userEvent.click(await screen.findByRole("button", { name: "Back up and reset" }));
    let dialog = within(await screen.findByRole("alertdialog"));
    await userEvent.click(dialog.getByRole("button", { name: "Cancel" }));
    expect(sent("reset_settings")).toHaveLength(0);

    await userEvent.click(screen.getByRole("button", { name: "Back up and reset" }));
    dialog = within(await screen.findByRole("alertdialog"));
    await userEvent.click(dialog.getByRole("button", { name: "Back up and reset" }));
    await screen.findByText("Chrome");
    expect(sent("reset_settings")).toHaveLength(1);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("does not offer a reset when the page is not running inside the app", async () => {
    vi.stubGlobal("isTauri", false);
    mount();
    await screen.findByRole("alert");
    expect(screen.queryByRole("button", { name: "Back up and reset" })).toBeNull();
    expect(backend).not.toHaveBeenCalled();
  });
});
