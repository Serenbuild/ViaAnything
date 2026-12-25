# SDD 023 — Require macOS 14

Status: implemented on `dev`. Reason and alternatives: ADR-0002. Replaces the macOS 12 target of SDD-001.

## Behavior

| ID | Requirement |
|---|---|
| M-01 | The app bundle declares macOS 14.0, so an older macOS refuses to open it and says why, instead of showing a blank window. |
| M-02 | The Swift helper is compiled for macOS 14.0 on arm64 and x86_64. |
| M-03 | The source installer stops with exit code 21 on macOS 13 or older, before it installs or downloads anything. |
| M-04 | `--check --json` reports `supported: false` there, and adds `macosVersion`. Existing fields keep their names and meaning. |
| M-05 | Both READMEs and the preview guides name macOS 14. |

## Risk

- Users of macOS 12 and 13 cannot install new versions. The release notes of the next version must say so; v0.1.3 stays available.
- A macOS version that cannot be read counts as unsupported.

## Acceptance

- `npm run test:release-contract`: every place names the same version.
- `npm run test:macos-installer`: macOS 13 is refused without a download; macOS 14 and later are accepted.
- After `npm run build`, the bundle's `LSMinimumSystemVersion` and both executables' `minos` are 14.0.
- Not covered: opening the app on a real macOS 13 or 14 system.

## Rollback

Revert the commit and rebuild. No stored data is involved.
