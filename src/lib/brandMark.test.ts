import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";

const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");
const svg = read("../../src-tauri/icons/icon.svg");
const app = read("../App.tsx");
const css = read("../styles.css");
const prepare = read("../../scripts/prepare-macos.sh");

describe("brand mark", () => {
  it("is a rose tile on the macOS icon grid", () => {
    expect(svg).toContain('<rect x="100" y="100" width="824" height="824" rx="185"');
    expect(svg).toContain("#F0789E");
    expect(svg).toContain("#C21240");
  });
  it("is eight dots in formation and one that left", () => {
    expect(svg.match(/<circle [^>]*r="52"/g)).toHaveLength(8);
    expect(svg.match(/<circle [^>]*r="92"/g)).toHaveLength(1);
  });
  it("is the same file in the sidebar as in the app bundle", () => {
    expect(app).toContain('import brandMark from "../src-tauri/icons/icon.svg";');
    expect(app).toContain('<img src={brandMark} alt=""/>');
  });
  it("spells the wordmark like the product name", () => {
    expect(app).toContain('>Launch<span className="text-[var(--primary)]">Anything</span>');
  });
  it("does not get recoloured by a theme", () => {
    const rules = css.split("\n").filter((line) => line.includes(".brand-symbol"));
    expect(rules.join("\n")).not.toContain("var(--primary");
  });
  it("regenerates bundle icons after the source changes", () => {
    expect(prepare).toContain('"$ROOT/src-tauri/icons/icon.svg" -nt "$ROOT/src-tauri/icons/icon.icns"');
  });
});
