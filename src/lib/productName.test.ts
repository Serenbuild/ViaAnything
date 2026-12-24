import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";

const read = (path: string) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");
const conf = JSON.parse(read("src-tauri/tauri.conf.json"));

describe("product name", () => {
  it("ships as ViaAnything", () => {
    expect(conf.productName).toBe("ViaAnything");
    expect(conf.identifier).toBe("dev.serenbuild.viaanything");
    expect(conf.app.windows[0].title).toBe("ViaAnything");
    expect(read("src/App.tsx")).toContain('>Via<span className="text-[var(--primary)]">Anything</span>');
  });
  it.each([
    "index.html", "package.json", "src-tauri/Cargo.toml", "src-tauri/tauri.conf.json", "src/App.tsx",
    "src/lib/translations.ts", "src/lib/i18n.tsx", "src/lib/theme.tsx", "src-tauri/native/Launcher.swift",
    "src-tauri/src/launch.rs", "src-tauri/src/main.rs", "src-tauri/src/lib.rs", "scripts/prepare-macos.sh",
  ])("keeps no old name in %s", (path) => {
    expect(read(path)).not.toMatch(/launch[-_ ]?anything/i);
  });
});
