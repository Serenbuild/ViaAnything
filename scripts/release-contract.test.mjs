import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const en = read("../README.md");
const zh = read("../README.zh-CN.md");
const workflow = read("../.github/workflows/release-draft.yml");
const pkg = JSON.parse(read("../package.json"));
const conf = JSON.parse(read("../src-tauri/tauri.conf.json"));

describe("bilingual public download documentation", () => {
  it("links official Releases, and does not claim unsigned previews are stable", () => {
    for (const doc of [zh, en]) {
      assert.match(doc, /github.com\/Serenbuild\/ViaAnything\/releases/);
      assert.match(doc, /unsigned|未签名/i);
      assert.match(doc, /Intel/);
    }
  });
  it("links both languages and keeps version in sync", () => {
    assert.equal(pkg.version, conf.version);
    assert.match(en, /README\.zh-CN\.md/);
    assert.match(zh, /README\.md/);
  });
});

describe("release workflow safety contract", () => {
  it("requires an explicit manual run from main and creates a draft", () => {
    assert.match(workflow, /workflow_dispatch:/);
    assert.match(workflow, /refs\/heads\/main/);
    assert.match(workflow, /--draft/);
    assert.match(workflow, /--prerelease/);
    assert.doesNotMatch(workflow, /--draft=false|--prerelease=false/);
  });
  it("checks arm64 main and helper, packages dmg/zip and produces sha256", () => {
    assert.match(workflow, /arm64/);
    assert.match(workflow, /lipo/);
    assert.match(workflow, /viaanything-macos-helper/);
    assert.match(workflow, /\.dmg/);
    assert.match(workflow, /\.zip/);
    assert.match(workflow, /shasum -a 256/);
    assert.match(workflow, /actions\/upload-artifact@/);
  });
  it("checks the release version before any GitHub release changes", () => {
    assert.match(workflow, /npm pkg get version/);
    assert.match(workflow, /tauri\.conf\.json/);
    assert.match(workflow, /gh release create/);
  });
});


const previewWorkflow = read("../.github/workflows/developer-preview.yml");
const previewDoc = read("../docs/UNSIGNED_PREVIEW.md");

describe("unsigned developer-preview workflow safety", () => {
  it("limits preview builds to opted-in preview branches or manual dispatch", () => {
    assert.match(previewWorkflow, /workflow_dispatch:/);
    assert.match(previewWorkflow, /release-preview\/\*\*/);
    assert.match(previewWorkflow, /contents: read/);
    assert.doesNotMatch(previewWorkflow, /gh release create|--draft=false|spctl --master-disable|xattr -cr/);
  });
  it("builds unsigned arm64 DMG and ZIP, verifies the helper and uploads checksum files", () => {
    assert.match(previewWorkflow, /uname -m/);
    assert.match(previewWorkflow, /lipo/);
    assert.match(previewWorkflow, /viaanything-macos-helper/);
    assert.match(previewWorkflow, /\.dmg/);
    assert.match(previewWorkflow, /\.zip/);
    assert.match(previewWorkflow, /shasum -a 256/);
    assert.match(previewWorkflow, /actions\/upload-artifact@/);
    assert.match(previewWorkflow, /retention-days:/);
  });
  it("documents per-app exception, checksum validation and unsigned status", () => {
    assert.match(previewDoc, /SHA256SUMS\.txt/);
    assert.match(previewDoc, /仍要打开/);
    assert.match(previewDoc, /Open Anyway/);
    assert.match(previewDoc, /unsigned|未签名/i);
    assert.match(previewDoc, /Apple Silicon/);
  });
});


const intelWorkflow = read("../.github/workflows/macos-intel-preview.yml");

describe("release version is never hardcoded", () => {
  it("takes release notes from the tag being released", () => {
    assert.match(workflow, /--notes-file "docs\/releases\/\$\{RELEASE_TAG\}\.md"/);
    assert.match(workflow, /test -f "docs\/releases\/\$\{RELEASE_TAG\}\.md"/);
    for (const flow of [workflow, previewWorkflow, intelWorkflow]) {
      assert.doesNotMatch(flow, /v\d+\.\d+\.\d+-macos|releases\/v\d+\.\d+\.\d+\.md|default: v\d/);
    }
  });
  it("ships bilingual notes for the current package version", () => {
    const path = `../docs/releases/v${pkg.version}.md`;
    assert.ok(existsSync(new URL(path, import.meta.url)), `missing ${path}`);
    const notes = read(path);
    for (const expected of [`ViaAnything v${pkg.version}`, /未签名/, /unsigned/i, /arm64/, /x86_64/, /LaunchAnything/]) {
      assert.ok(typeof expected === "string" ? notes.includes(expected) : expected.test(notes), String(expected));
    }
  });
});

describe("unsigned bundles are still sealed", () => {
  it("ad-hoc signs the whole app and verifies the seal in every packaging lane", () => {
    assert.equal(conf.bundle.macOS.signingIdentity, "-");
    assert.equal(conf.bundle.macOS.hardenedRuntime, false);
    for (const flow of [workflow, previewWorkflow, intelWorkflow]) {
      assert.match(flow, /codesign --verify --deep --strict "\$APP"/);
    }
  });
});

describe("supported macOS version", () => {
  it("is the same for the app, the helper, the installer and the documentation", () => {
    const minimum = conf.bundle.macOS.minimumSystemVersion;
    assert.equal(minimum, "14.0");
    const major = minimum.split(".")[0];
    for (const arch of ["arm64", "x86_64"]) assert.ok(read("./prepare-macos.sh").includes(`"${arch}-apple-macos${minimum}"`), arch);
    assert.match(read("./install-macos.sh"), new RegExp(`^MIN_MACOS=${major}$`, "m"));
    for (const doc of [en, zh]) assert.ok(doc.includes(`badge/macOS-${major}%2B`));
    for (const doc of [en, zh, previewDoc, read("../docs/INTEL_PREVIEW.md"), read("../docs/AGENT_INSTALL.md")]) {
      const named = [...doc.matchAll(/macOS (\d+)\+/g)].map(([, version]) => version);
      assert.ok(named.length > 0);
      assert.deepEqual(named.filter((version) => version !== major), []);
    }
  });
});
