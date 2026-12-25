// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { toast, Toaster } from "sonner";
import { I18nProvider } from "@/lib/i18n";
import type { ProxyProfile } from "@/lib/models";
import { ProxyEditor } from "./ProxyEditor";

const profile: ProxyProfile = { id: "p", name: "Local", scheme: "http", host: "127.0.0.1", port: 7890, bypass: ["localhost"] };
const backend = vi.fn(async (): Promise<unknown> => ({ reachable: true, latencyMs: 1 }));

beforeEach(() => {
  backend.mockClear();
  localStorage.setItem("viaanything.locale", "en");
  vi.stubGlobal("isTauri", true);
  vi.stubGlobal("__TAURI_INTERNALS__", { invoke: backend });
});
afterEach(() => { toast.dismiss(); cleanup(); vi.unstubAllGlobals(); localStorage.clear(); });

function mount() {
  const onSave = vi.fn(async (_: ProxyProfile) => {});
  render(<I18nProvider><ProxyEditor open initial={profile} onOpenChange={() => {}} onSave={onSave}/><Toaster/></I18nProvider>);
  return { onSave, bypass: screen.getByLabelText<HTMLInputElement>(/BYPASS HOSTS/) };
}

describe("bypass hosts field", () => {
  it("keeps commas while typing and saves a clean list", async () => {
    const { onSave, bypass } = mount();
    await userEvent.type(bypass, ", example.com,");
    expect(bypass.value).toBe("localhost, example.com,");
    await userEvent.click(screen.getByRole("button", { name: "Save proxy" }));
    await waitFor(() => expect(onSave).toHaveBeenCalledOnce());
    expect(onSave.mock.calls[0][0].bypass).toEqual(["localhost", "example.com"]);
  });

  it("can be emptied", async () => {
    const { onSave, bypass } = mount();
    await userEvent.clear(bypass);
    await userEvent.click(screen.getByRole("button", { name: "Save proxy" }));
    await waitFor(() => expect(onSave).toHaveBeenCalledOnce());
    expect(onSave.mock.calls[0][0].bypass).toEqual([]);
  });

  it("tests the port with the list as typed", async () => {
    const { bypass } = mount();
    await userEvent.type(bypass, ",::1");
    await userEvent.click(screen.getByRole("button", { name: "Test port" }));
    await waitFor(() => expect(backend).toHaveBeenCalledWith("test_proxy", { profile: { ...profile, bypass: ["localhost", "::1"] } }, undefined));
  });

  it("still rejects entries that would break the launch arguments", async () => {
    const { onSave, bypass } = mount();
    await userEvent.type(bypass, ", a;b");
    await userEvent.click(screen.getByRole("button", { name: "Save proxy" }));
    expect(onSave).not.toHaveBeenCalled();
  });
});

describe("port field", () => {
  it("can be emptied and typed again", async () => {
    const { onSave } = mount();
    const port = screen.getByLabelText<HTMLInputElement>(/PORT/);
    await userEvent.clear(port);
    expect(port.value).toBe("");
    await userEvent.click(screen.getByRole("button", { name: "Test port" }));
    expect(await screen.findByText("Port must be between 1 and 65535.")).toBeTruthy();
    expect(backend).not.toHaveBeenCalled();
    await userEvent.type(port, "1080");
    expect(port.value).toBe("1080");
    await userEvent.click(screen.getByRole("button", { name: "Save proxy" }));
    await waitFor(() => expect(onSave).toHaveBeenCalledOnce());
    expect(onSave.mock.calls[0][0].port).toBe(1080);
  });
});

describe("port test", () => {
  it("names the tested address, even when the form changed meanwhile", async () => {
    let reply = (_: unknown) => {};
    backend.mockImplementationOnce(() => new Promise((resolve) => { reply = resolve; }));
    mount();
    const test = screen.getByRole<HTMLButtonElement>("button", { name: "Test port" });
    await userEvent.click(test);
    expect(test.disabled).toBe(true);
    await userEvent.type(screen.getByLabelText(/PORT/), "1");
    expect(test.disabled).toBe(false);
    reply({ reachable: true, latencyMs: 3 });
    expect(await screen.findByText("Port reachable: 127.0.0.1:7890 · 3 ms")).toBeTruthy();
  });
});
