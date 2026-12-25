# SDD 027 — v0.1.4 unsigned Pre-release

Status: published on 2026-12-25 from 43f4caff484d433c6eb5f08885c99fe667d18e9a.

## Problem

The public download is v0.1.3. The changes of specs 021 to 026 are on `main` only. The pinned actions still target Node.js 20, which GitHub has deprecated.

## Scope

- Version 0.1.4 in `package.json`, `tauri.conf.json`, `Cargo.toml` and both lock files.
- Release notes in both languages. They say that macOS 12 and 13 stay on v0.1.3 (spec 023).
- Actions move to the first maintained versions that run on Node.js 24, pinned to commits. The release build turns off the npm cache that newer `setup-node` versions can enable by themselves (L-05).
- Publish `v0.1.4` from `main` as an **unsigned, unnotarized Pre-release** with DMG and app ZIP for arm64 and x86_64, `SHA256SUMS.txt` and `BUILD_INFO_x86_64.txt`. Both architectures come from the same commit.
- README download links move to v0.1.4 only after the files are public, and point macOS 12 and 13 to v0.1.3.

Signing with a Developer ID, notarization and Windows builds are out of scope.

## Risk

- This is the first run of the split release workflow (spec 025). If the `publish` job fails, no draft exists and nothing is public.
- The Intel build is tested on an Intel runner, but not on a user's Intel Mac. The notes say so.
- Unsigned builds trigger Gatekeeper warnings.

## Acceptance

- `npm run test:release-contract` and CI pass; both packaging workflows pass on the same commit.
- `codesign --verify --deep --strict` passes for the app in every DMG and ZIP, which contain version 0.1.4, identifier `dev.serenbuild.viaanything`, minimum system 14.0, and a main binary and helper of the named architecture.
- The published files match `SHA256SUMS.txt`. The release has `prerelease=true` and `draft=false`, and its tag points to the built commit.
- The downloaded arm64 app opens its window.

## Rollback

Turn the release back into a draft or delete it; v0.1.3 stays available. Never replace files under the same tag without saying so.
