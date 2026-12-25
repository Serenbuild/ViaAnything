// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { toast, Toaster } from "sonner";
import App from "./App";
import { I18nProvider } from "./lib/i18n";
import type { AppState, ProxyProfile } from "./lib/models";
import { version } from "../package.json";
import { ThemeProvider } from "./lib/theme";

const saved: AppState = {
  schemaVersion: 1,
  profiles: [
    { id: "p", name: "Local", scheme: "http", host: "127.0.0.1", port: 7890, bypass: ["localhost"] },
    { id: "q", name: "Spare", scheme: "http", host: "127.0.0.1", port: 1080, bypass: [] },
  ],
  apps: [{ id: "a", name: "Chrome", appPath: "/Applications/Google Chrome.app", profileId: "p", mode: "chromium" }],
};
const DAMAGED = { code: "settingsDamaged", detail: "EOF at line 1", path: "/config/state.json" };

let state: AppState;
let loadFailure: unknown;
let replies: Record<string, (args?: { id?: string; profile?: ProxyProfile }) => unknown>;
let confirmSpy: ReturnType<typeof vi.fn>;
const backend = vi.fn(async (command: string, args?: { id?: string; profile?: ProxyProfile }): Promise<unknown> => {
  if (replies[command]) return replies[command](args);
  switch (command) {
    case "load_state": if (loadFailure) throw loadFailure; return state;
    case "delete_app": return state = { ...state, apps: state.apps.filter((app) => app.id !== args?.id) };
    case "delete_profile": return state = { ...state, profiles: state.profiles.filter((profile) => profile.id !== args?.id) };
    case "save_profile": return state = { ...state, profiles: state.profiles.map((profile) => profile.id === args?.profile?.id ? args.profile : profile) };
    case "reset_settings": loadFailure = null; return { state, backup: "/config/state.damaged-1.json" };
    default: return null;
  }
});
const sent = (command: string) => backend.mock.calls.filter(([name]) => name === command);

beforeEach(() => {
  state = structuredClone(saved);
  loadFailure = null;
  replies = {};
  backend.mockClear();
  localStorage.setItem("viaanything.locale", "en");
  // Radix measures radio buttons; jsdom has no layout.
  vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
  vi.stubGlobal("isTauri", true);
  vi.stubGlobal("__TAURI_INTERNALS__", { invoke: backend, metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } } });
  // What tauri-plugin-dialog does to every page: a Promise is always truthy.
  confirmSpy = vi.fn(async () => false);
  vi.stubGlobal("confirm", confirmSpy);
});
afterEach(() => { toast.dismiss(); cleanup(); vi.unstubAllGlobals(); localStorage.clear(); });

const mount = () => render(<ThemeProvider><I18nProvider><App/><Toaster/></I18nProvider></ThemeProvider>);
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
    const banner = await screen.findByRole("alert");
    expect(banner.textContent).toContain("The settings file is damaged");
    expect(banner.textContent).toContain("Technical detail: EOF at line 1");
    expect(banner.textContent).toContain("Location: /config/state.json");

    await userEvent.click(screen.getByRole("button", { name: "简体中文" }));
    expect(banner.textContent).toContain("配置文件已损坏");
    expect(banner.textContent).toContain("技术详情：EOF at line 1");
    expect(banner.textContent).toContain("位置：/config/state.json");
    expect(banner.textContent).not.toContain("damaged");
    await userEvent.click(screen.getByRole("button", { name: "English" }));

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

describe("port tests and launches in progress", () => {
  /** Replies that arrive when the test says so, by `host:port` or application ID. */
  function pending(command: string) {
    const settle: Record<string, { resolve: (value: unknown) => void; reject: (error: unknown) => void }> = {};
    replies[command] = (args) => new Promise((resolve, reject) => { settle[args?.id ?? `${args?.profile?.host}:${args?.profile?.port}`] = { resolve, reject }; });
    return settle;
  }
  const card = (name: string) => within(screen.getByText(name).closest<HTMLElement>(".proxy-card")!);
  const busy = (label: string) => screen.getByLabelText<HTMLButtonElement>(label).disabled;
  async function changePort(name: string, port: string) {
    await userEvent.click(screen.getByLabelText(`Edit ${name}`));
    const field = within(await screen.findByRole("dialog")).getByLabelText(/PORT/);
    await userEvent.clear(field);
    await userEvent.type(field, port);
    await userEvent.click(screen.getByRole("button", { name: "Save proxy" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  }
  async function mountProxies() {
    mount();
    await screen.findByText("Chrome");
    await openProxies();
  }

  it("shows a result only for the address that was tested", async () => {
    replies.test_proxy = () => ({ reachable: true, latencyMs: 1 });
    await mountProxies();
    await userEvent.click(screen.getByLabelText("Test Local"));
    await card("Local").findByText("TCP port reachable");
    expect(card("Spare").queryByText("TCP port reachable")).toBeNull();

    await changePort("Local", "7891");
    expect(card("Local").getByText("127.0.0.1:7891")).toBeTruthy();
    expect(card("Local").getByText("No test result yet")).toBeTruthy();
  });

  it("ignores a late reply about the previous address", async () => {
    const replyTo = pending("test_proxy");
    await mountProxies();
    await userEvent.click(screen.getByLabelText("Test Local"));
    await changePort("Local", "7891");
    expect(busy("Test Local")).toBe(false);
    await userEvent.click(screen.getByLabelText("Test Local"));
    replyTo["127.0.0.1:7891"].resolve({ reachable: false, latencyMs: null });
    await card("Local").findByText("TCP port unreachable");
    replyTo["127.0.0.1:7890"].resolve({ reachable: true, latencyMs: 1 });
    await screen.findByText("Local · Port reachable: 127.0.0.1:7890");
    expect(card("Local").getByText("TCP port unreachable")).toBeTruthy();
  });

  it("drops the old result when a new test fails with an error", async () => {
    replies.test_proxy = () => ({ reachable: true, latencyMs: 1 });
    await mountProxies();
    await userEvent.click(screen.getByLabelText("Test Local"));
    await card("Local").findByText("TCP port reachable");
    replies.test_proxy = () => { throw { code: "proxyHostUnresolved", detail: null }; };
    await userEvent.click(screen.getByLabelText("Test Local"));
    await screen.findByText(/host name could not be found/);
    expect(card("Local").getByText("No test result yet")).toBeTruthy();
  });

  it("keeps the progress of two tests apart", async () => {
    const replyTo = pending("test_proxy");
    await mountProxies();
    await userEvent.click(screen.getByLabelText("Test Local"));
    await userEvent.click(screen.getByLabelText("Test Spare"));
    expect([busy("Test Local"), busy("Test Spare")]).toEqual([true, true]);
    replyTo["127.0.0.1:7890"].resolve({ reachable: true, latencyMs: 1 });
    await waitFor(() => expect(busy("Test Local")).toBe(false));
    expect(busy("Test Spare")).toBe(true);
  });

  it("keeps the progress of two launches apart", async () => {
    state.apps.push({ ...state.apps[0], id: "b", name: "Slack" });
    const replyTo = pending("launch_app");
    mount();
    await screen.findByText("Slack");
    const buttons = () => screen.getAllByRole<HTMLButtonElement>("button", { name: "Launch" });
    await userEvent.click(buttons()[0]);
    await userEvent.click(buttons()[1]);
    expect(buttons().map((button) => button.disabled)).toEqual([true, true]);
    replyTo.a.reject({ code: "alreadyRunning", detail: null });
    await waitFor(() => expect(buttons().map((button) => button.disabled)).toEqual([false, true]));
  });
});

describe("keyboard shortcuts", () => {
  const nav = (name: string) => userEvent.click(screen.getByRole("button", { name: new RegExp(`^${name}`) }));
  async function mountReady() {
    mount();
    await screen.findByText("Chrome");
  }

  it("moves to the search box from every page", async () => {
    await mountReady();
    for (const page of ["About & safety", "Proxy profiles", "Applications"]) {
      await nav(page);
      await userEvent.keyboard("{Meta>}k{/Meta}");
      expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Applications.");
      expect(document.activeElement).toBe(screen.getByLabelText("Search..."));
    }
  });

  it("keeps an open form as it is", async () => {
    await mountReady();
    await userEvent.click(screen.getByLabelText("Edit Chrome"));
    const name = within(await screen.findByRole("dialog")).getByLabelText<HTMLInputElement>("DISPLAY NAME");
    await userEvent.type(name, " Beta");
    // Not userEvent: it would also type the letters, which no browser does.
    for (const key of ["n", "k"]) fireEvent.keyDown(name, { key, metaKey: true });
    expect(name.value).toBe("Chrome Beta");
    expect(document.activeElement).toBe(name);
  });

  it("opens a new form", async () => {
    await mountReady();
    await userEvent.keyboard("{Meta>}n{/Meta}");
    expect(within(await screen.findByRole("dialog")).getByLabelText<HTMLInputElement>("DISPLAY NAME").value).toBe("");
  });

  it("does not put a form on top of a question", async () => {
    await mountReady();
    await userEvent.click(screen.getByLabelText("Remove Chrome"));
    await screen.findByRole("alertdialog");
    await userEvent.keyboard("{Meta>}n{/Meta}");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it.each(["{Control>}n{/Control}", "{Control>}{Meta>}n{/Meta}{/Control}", "{Meta>}{Shift>}n{/Shift}{/Meta}"])("leaves %s to macOS", async (keys) => {
    await mountReady();
    await userEvent.keyboard(keys);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("does nothing while the settings are not loaded", async () => {
    loadFailure = DAMAGED;
    mount();
    await screen.findByRole("alert");
    await userEvent.keyboard("{Meta>}n{/Meta}");
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("settings changed by another copy of the app", () => {
  it("offers a recovery when the file was damaged meanwhile", async () => {
    mount();
    await userEvent.click(await screen.findByLabelText("Remove Chrome"));
    replies.delete_app = () => { loadFailure = DAMAGED; throw DAMAGED; };
    await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Remove" }));
    expect((await screen.findByRole("alert")).textContent).toContain("The settings file is damaged");
    expect(screen.getByRole("button", { name: "Back up and reset" })).toBeTruthy();
  });

  it("shows the current list after a refused change", async () => {
    mount();
    await screen.findByText("Chrome");
    await openProxies();
    replies.delete_profile = () => { state = { ...state, profiles: state.profiles.slice(0, 1) }; throw { code: "lastProfile", detail: null }; };
    await userEvent.click(screen.getByLabelText("Delete Spare"));
    await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(screen.queryByText("Spare")).toBeNull());
  });
});

describe("about this version", () => {
  it("shows the version of the build", async () => {
    mount();
    expect(await screen.findByText(`v${version}`)).toBeTruthy();
  });

  it("opens the project page through the app, and gives the address when that fails", async () => {
    mount();
    await userEvent.click(await screen.findByText("About & safety"));
    const link = screen.getByRole("button", { name: "View on GitHub" });
    await userEvent.click(link);
    expect(sent("open_project_page")).toHaveLength(1);
    replies.open_project_page = () => { throw { code: "linkNotOpened", detail: "https://github.com/Serenbuild/ViaAnything" }; };
    await userEvent.click(link);
    expect(await screen.findByText(/browser could not be opened/)).toBeTruthy();
    expect(screen.getByText(/https:\/\/github.com\/Serenbuild\/ViaAnything/)).toBeTruthy();
  });
});

describe("messages in the selected language", () => {
  const fail = (code: string, detail: string | null = null, path: string | null = null) => () => { throw { code, detail, path }; };
  beforeEach(() => localStorage.setItem("viaanything.locale", "zh-CN"));

  it("explains a refused launch and what to do about it", async () => {
    replies.launch_app = fail("alreadyRunning");
    mount();
    await userEvent.click(await screen.findByRole("button", { name: "启动" }));
    expect(await screen.findByText("无法启动 Chrome")).toBeTruthy();
    expect(await screen.findByText(/应用已在运行.*完全退出/)).toBeTruthy();
  });

  it("shows technical detail below the explanation", async () => {
    replies.launch_app = fail("proxyUnreachable", "127.0.0.1:7890");
    mount();
    await userEvent.click(await screen.findByRole("button", { name: "启动" }));
    expect(await screen.findByText("技术详情：127.0.0.1:7890")).toBeTruthy();
    expect(screen.getByText(/请确认代理客户端正在运行/)).toBeTruthy();
  });

  it("says where the settings are when a change cannot be saved", async () => {
    replies.delete_app = fail("settingsNotSaved", "Permission denied (os error 13)", "/config/state.json");
    mount();
    await userEvent.click(await screen.findByLabelText("移除 Chrome"));
    await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "移除" }));
    expect(await screen.findByText(/更改没有保存成功/)).toBeTruthy();
    expect(screen.getByText("位置：/config/state.json")).toBeTruthy();
  });

  it("explains why a proxy in use cannot be deleted", async () => {
    replies.delete_profile = fail("profileInUse");
    mount();
    await screen.findByText("Chrome");
    await userEvent.click(within(screen.getByRole("navigation", { name: "工作台" })).getByText("代理配置"));
    await userEvent.click(screen.getByLabelText("删除 Local"));
    await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "删除" }));
    expect(await screen.findByText(/还有应用在使用这个代理/)).toBeTruthy();
    expect(screen.getByText("Local")).toBeTruthy();
  });

  it.each([[true, /只测试了 TCP 端口/], [false, /请确认代理客户端正在运行/]])("describes a port test (reachable: %s)", async (reachable, text) => {
    replies.test_proxy = () => ({ reachable, latencyMs: 1 });
    mount();
    await screen.findByText("Chrome");
    await userEvent.click(within(screen.getByRole("navigation", { name: "工作台" })).getByText("代理配置"));
    await userEvent.click(screen.getByLabelText("测试 Local"));
    expect(await screen.findByText(text)).toBeTruthy();
  });

  it("reports a successful launch without promising routing", async () => {
    replies.launch_app = () => ({ pid: 4242 });
    mount();
    await userEvent.click(await screen.findByRole("button", { name: "启动" }));
    expect(await screen.findByText(/4242.*不保证/)).toBeTruthy();
  });
});
