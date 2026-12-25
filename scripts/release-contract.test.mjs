import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const en = read("../README.md");
const zh = read("../README.zh-CN.md");
const workflow = read("../.github/workflows/release-draft.yml");
const pkg = JSON.parse(read("../package.json"));
const conf = JSON.parse(read("../src-tauri/tauri.conf.json"));

/** The text of each job in a workflow. */
function jobs(text) {
  const parts = text.slice(text.indexOf("\njobs:\n") + 7).split(/^  ([\w-]+):\n/m).slice(1);
  return Object.fromEntries(parts.flatMap((name, index) => index % 2 ? [] : [[name, parts[index + 1]]]));
}
/** The shell script of a named step. */
function script(text, step) {
  const [, body] = text.split(`- name: ${step}\n`)[1].split(/^ {8}run: \|\n/m);
  return body.split(/^(?! {10}|$)/m)[0].replace(/^ {10}/gm, "");
}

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
  it("builds without write access and publishes without running project code", () => {
    const { build, publish } = jobs(workflow);
    assert.match(build, /^    permissions:\n      contents: read\n/m);
    assert.doesNotMatch(build, /: write|gh release/);
    assert.match(publish, /^    permissions:\n      contents: write\n/m);
    assert.match(publish, /^    needs: build$/m);
    assert.doesNotMatch(publish, /npm|npx|node |cargo|bash |\.\/|scripts\//);
    assert.match(publish, /sparse-checkout: docs\/releases/);
  });
  it("gives a token to single steps only, and never keeps it in the checkout", () => {
    assert.doesNotMatch(workflow, /^ {0,6}(GH|GITHUB)_TOKEN:/m);
    assert.equal(workflow.match(/actions\/checkout@/g).length, workflow.match(/persist-credentials: false/g).length);
  });
  it("tests everything that CI tests, starting without a cache", () => {
    const { build } = jobs(workflow);
    const ci = read("../.github/workflows/ci.yml");
    const tests = [...ci.matchAll(/npm (?:run )?(test\S*|typecheck|doctor|prepare:macos)/g)].map(([command]) => command);
    assert.ok(tests.length >= 9);
    assert.deepEqual(tests.filter((command) => !new RegExp(`${command}$`, "m").test(build)), []);
    const off = /^ +package-manager-cache: false\n/m;
    assert.match(build, off);
    assert.doesNotMatch(build.replace(off, ""), /cache/i);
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

describe("draft creation", () => {
  const tag = "v9.9.9";
  const files = ["dmg", "app.zip"].map((end) => `ViaAnything_${tag}_macos_arm64_UNSIGNED${end === "dmg" ? "." : "_"}${end}`);
  /** Runs the publish steps with a stand-in for `gh`. */
  function publish({ change = () => {}, releases = "v0.1.3", lookup = 0 } = {}) {
    const root = mkdtempSync(join(tmpdir(), "viaanything-publish-"));
    try {
      for (const dir of ["bin", "release-assets", "docs/releases"]) mkdirSync(join(root, dir), { recursive: true });
      writeFileSync(join(root, "docs/releases", `${tag}.md`), "notes");
      const sums = files.map((name) => {
        writeFileSync(join(root, "release-assets", name), name);
        return `${createHash("sha256").update(name).digest("hex")}  ${name}\n`;
      });
      writeFileSync(join(root, "release-assets/SHA256SUMS.txt"), sums.join(""));
      change(join(root, "release-assets"));
      writeFileSync(join(root, "bin/gh"), `#!/bin/sh\nif [ "$2" = list ]; then echo "$RELEASES"; exit ${lookup}; fi\necho "$@" > created\n`, { mode: 0o755 });
      // Bash reads this file when its input is a socket, as it is here, unless told otherwise.
      writeFileSync(join(root, ".bashrc"), "exit 4\n");
      const job = jobs(workflow).publish;
      const steps = ["Accept only the expected files", "Create GitHub draft prerelease — do not publish"].map((step) => script(job, step));
      let status = 0;
      for (const step of steps) if (status === 0) status = spawnSync("bash", ["--noprofile", "--norc", "-eo", "pipefail", "-c", step], { // As GitHub does.
        cwd: root, encoding: "utf8",
        env: { HOME: root, PATH: `${join(root, "bin")}:${process.env.PATH}`, RELEASE_TAG: tag, RELEASES: releases, GITHUB_REPOSITORY: "o/r", GITHUB_SHA: "c".repeat(40) },
      }).status;
      return { status, created: existsSync(join(root, "created")) ? readFileSync(join(root, "created"), "utf8") : null };
    } finally { rmSync(root, { recursive: true, force: true }); }
  }

  it("publishes the checked files as a draft of the built commit", () => {
    const { status, created } = publish();
    assert.equal(status, 0);
    for (const part of [...files, "SHA256SUMS.txt", "--draft", "--prerelease", `--target ${"c".repeat(40)}`]) assert.ok(created.includes(part), part);
  });
  for (const [reason, options] of [
    ["a changed file", { change: (dir) => writeFileSync(join(dir, files[0]), "other") }],
    ["an extra file", { change: (dir) => writeFileSync(join(dir, "extra.dmg"), "x") }],
    ["a missing file", { change: (dir) => rmSync(join(dir, files[1])) }],
    ["a checksum list that leaves out a file", { change: (dir) => writeFileSync(join(dir, "SHA256SUMS.txt"), readFileSync(join(dir, "SHA256SUMS.txt"), "utf8").split("\n")[0] + "\n") }],
    ["an existing draft or release", { releases: `v0.1.3\n${tag}` }],
    ["a failed release lookup", { lookup: 1 }],
  ]) it(`stops at ${reason}`, () => {
    const { status, created } = publish(options);
    assert.notEqual(status, 0);
    assert.equal(created, null);
  });
});

describe("fixed dependencies", () => {
  const workflows = readdirSync(new URL("../.github/workflows/", import.meta.url)).map((name) => [name, read(`../.github/workflows/${name}`)]);

  it("locks npm packages for both processors, without download addresses", () => {
    const lock = JSON.parse(read("../package-lock.json"));
    assert.equal(lock.version, pkg.version);
    const { "": project, ...packages } = lock.packages;
    assert.deepEqual([project.dependencies, project.devDependencies], [pkg.dependencies, pkg.devDependencies]);
    for (const [path, entry] of Object.entries(packages)) {
      assert.equal(entry.resolved, undefined, path);
      assert.ok(entry.integrity || entry.inBundle, path);
      if (path.endsWith("darwin-arm64")) assert.ok(packages[path.replace(/arm64$/, "x64")], `${path} has no Intel counterpart`);
    }
    assert.match(read("../.npmrc"), /^omit-lockfile-registry-resolved=true$/m);
  });
  it("locks Rust crates from crates.io", () => {
    const lock = read("../src-tauri/Cargo.lock");
    const version = read("../src-tauri/Cargo.toml").match(/^version = "(.+)"$/m)[1];
    assert.equal(version, pkg.version);
    assert.ok(lock.includes(`name = "viaanything"\nversion = "${version}"\n`));
    assert.deepEqual([...new Set(lock.match(/^source = .+$/gm))], ['source = "registry+https://github.com/rust-lang/crates.io-index"']);
  });
  it("refuses to change a lock file while building or testing", () => {
    for (const name of ["build", "build:macos-intel", "test:rust"]) assert.match(pkg.scripts[name], / --locked/, name);
    for (const [name, text] of workflows) {
      assert.match(text, /npm ci/, name);
      assert.doesNotMatch(text, /npm (install|i) /, name);
    }
  });
  it("pins every action to a commit", () => {
    for (const [name, text] of workflows) for (const [line] of text.matchAll(/uses:.*/g)) {
      assert.match(line, /^uses: [\w-]+\/[\w-]+@[0-9a-f]{40} # \S+/, `${name}: ${line}`);
    }
  });
});
