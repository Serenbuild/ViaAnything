# SDD 025 — Separate release permissions, locked dependencies

Status: implemented on `dev`. Replaces criterion 7 of SDD-003.

## Problem

- The release workflow gave its only job a token that can write to the repository, for all steps. Every npm install script, Cargo build script and test could read it, and could have replaced a published DMG.
- No lock file was committed. CI, the release build and the source installer each resolved indirect dependencies on their own, so a fixed commit did not mean fixed contents.
- Actions were referenced by tags and branches that their owners can move.
- The release build ran fewer tests than CI, and could start from a dependency cache.

## Behavior

| ID | Requirement |
|---|---|
| L-01 | The release `build` job has read access only. It installs, tests, builds and uploads the files with their checksums. |
| L-02 | The `publish` job has write access and runs no project code: no npm, Cargo or scripts from the repository. It accepts exactly the expected files, checks the checksums and creates the draft. |
| L-03 | Only single steps receive a token, never a whole job. |
| L-04 | An existing tag or release, drafts included, stops the release. So does a failed lookup. |
| L-05 | The release build runs every test that CI runs, without a dependency cache. |
| L-06 | `package-lock.json` and `src-tauri/Cargo.lock` are committed. Workflows, the source installer and the build scripts fail when a lock file does not match its manifest, instead of updating it. |
| L-07 | `package-lock.json` holds integrity hashes but no download addresses, so a private mirror never ends up in the repository. It covers Apple Silicon and Intel. |
| L-08 | The source installer still builds versions from before the lock files, and says that their dependencies are not fixed. |
| L-09 | Every action is pinned to a full commit, with its version in a comment. |

## Risk

- Checksums protect the hand-over between the jobs. They do not prove that a dependency is harmless.
- The Rust and Node.js toolchains still follow the current stable and 22 releases.
- Pinned versions get no security fixes by themselves; updating is a deliberate change (see `docs/RELEASING.md`).
- Git refuses to pull over an untracked lock file. Contributors who have one delete it first.

## Acceptance

- `npm run test:release-contract`: L-01 to L-03, L-05 to L-07 and L-09. The publish steps also run with a stand-in for `gh`, for good files, a changed file, an extra file, an existing draft and a failed lookup.
- `npm run test:macos-installer-e2e`: L-06 and L-08.
- `npm ci` with npm 10 and 11 leaves the lock file unchanged.
- A changed manifest without a new lock file stops the build.
- Not covered until it runs on GitHub from `main`: the workflow itself.

## Rollback

Revert the commit. Published releases are not affected.
