// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { I18nProvider } from "@/lib/i18n";
import type { ProxyProfile } from "@/lib/models";
import { ProxyEditor } from "./ProxyEditor";

const profile: ProxyProfile = { id: "p", name: "Local", scheme: "http", host: "127.0.0.1", port: 7890, bypass: ["localhost"] };
const backend = vi.fn(async () => ({ reachable: true, latencyMs: 1, message: "ok" }));

beforeEach(() => {
  backend.mockClear();
  localStorage.setItem("viaanything.locale", "en");
  vi.stubGlobal("isTauri", true);
  vi.stubGlobal("__TAURI_INTERNALS__", { invoke: backend });
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); localStorage.clear(); });

function mount() {
  const onSave = vi.fn(async (_: ProxyProfile) => {});
  render(<I18nProvider><ProxyEditor open initial={profile} onOpenChange={() => {}} onSave={onSave}/></I18nProvider>);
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
