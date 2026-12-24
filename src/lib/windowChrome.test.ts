import { describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { syncWindowTheme } from "./windowChrome";

const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");
const conf = JSON.parse(read("../../src-tauri/tauri.conf.json"));
const capability = JSON.parse(read("../../src-tauri/capabilities/default.json"));
const app = read("../App.tsx");
const css = read("../styles.css");

describe("immersive macOS title bar", () => {
  it("overlays the title bar on the web content and hides the title text", () => {
    const window = conf.app.windows[0];
    expect(window.titleBarStyle).toBe("Overlay");
    expect(window.hiddenTitle).toBe(true);
    expect(window.title).toBe("LaunchAnything");
  });
  it("grants the window permissions that dragging and theme sync need", () => {
    expect(capability.permissions).toContain("core:window:allow-start-dragging");
    expect(capability.permissions).toContain("core:window:allow-set-theme");
  });
  it("keeps the sidebar and the header draggable", () => {
    expect(app).toContain('<aside className="sidebar" data-tauri-drag-region="deep">');
    expect(app).toContain('<header className="topbar" data-tauri-drag-region="deep">');
  });
  it("reserves room for the window buttons and pins the header", () => {
    expect(css).toMatch(/\.sidebar \{[^}]*padding: 52px /);
    expect(css).toMatch(/\.topbar \{[^}]*position: sticky; top: 0;/);
  });
});

describe("native window appearance", () => {
  it.each([["rose", "light"], ["parasol", "light"], ["monochrome", "dark"]] as const)(
    "uses the %s theme's own appearance (%s), not the system's",
    async (theme, expected) => {
      const apply = vi.fn().mockResolvedValue(undefined);
      await syncWindowTheme(theme, () => true, apply);
      expect(apply).toHaveBeenCalledWith(expected);
    },
  );
  it("does nothing in a browser preview", async () => {
    const apply = vi.fn();
    await syncWindowTheme("rose", () => false, apply);
    expect(apply).not.toHaveBeenCalled();
  });
  it("does not surface a native failure to the UI", async () => {
    const apply = vi.fn().mockRejectedValue(new Error("denied"));
    await expect(syncWindowTheme("rose", () => true, apply)).resolves.toBeUndefined();
  });
});
