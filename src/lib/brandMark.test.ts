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
    expect(app).toContain('import brandMark from "../src-tauri/icons/icon.svg?raw";');
    expect(app).toContain("dangerouslySetInnerHTML={{ __html: brandMark }}");
  });
  it("spells the wordmark like the product name", () => {
    expect(app).toContain('>Via<span className="text-[var(--primary)]">Anything</span>');
  });
  it.each(["parasol", "monochrome"])("is recoloured by the %s theme", (theme) => {
    expect(css).toMatch(new RegExp(`:root\\[data-theme="${theme}"\\] \\.brand-symbol \\{ --brand-from:`));
  });
  it("matches the Dock icon in the default rose theme", () => {
    expect(css).toMatch(/\.brand-symbol \{ --brand-from:#F0789E; --brand-to:#C21240; --brand-dot:#fff;/);
  });
  it("sizes the wordmark for the 40px mark", () => {
    expect(css).toMatch(/\.brand-text \{ font-size: 18px;/);
  });
  it("regenerates bundle icons after the source changes", () => {
    expect(prepare).toContain('"$ROOT/src-tauri/icons/icon.svg" -nt "$ROOT/src-tauri/icons/icon.icns"');
  });
});
