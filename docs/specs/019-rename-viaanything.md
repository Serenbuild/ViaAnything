# 019 — Rename LaunchAnything to ViaAnything / 产品改名 (0.1.3)

## Problem
The name LaunchAnything collides with another product.

## Behavior
- Product name, window title, sidebar wordmark, UI copy, package/crate/binary/helper names, installer,
  workflows, current documentation and the GitHub repository (`Serenbuild/ViaAnything`) use **ViaAnything**.
- Bundle identifier changes from `dev.serenbuild.launchanything` to `dev.serenbuild.viaanything`.
- On first start the app copies `state.json` from the old config directory into the new one. It copies only
  when the new one has no `state.json`, never overwrites, and never deletes or edits the old file.
- The installer logs a hint when an old `~/Applications/LaunchAnything.app` is present; it does not remove it.

## Not renamed
- Published `v0.1.0` tag, release and asset file names; download links keep those file names.
- Historical records: earlier specs, ADRs, release notes and design explorations.

## Known limitations
- Theme and language preferences are stored per bundle identifier by WebKit and reset to their defaults.
- The script installer no longer reuses the Node toolchain it put under the old Application Support folder.

## Acceptance
- No user-visible "LaunchAnything" remains in the running app.
- Existing proxy profiles and apps appear after upgrading.
- TypeScript, Vitest, Rust (including the migration tests), launcher, installer and bundle checks pass.

## Rollback
Revert the commit and rebuild. The old config directory is untouched, so the previous app reads it as before;
edits made after the upgrade stay in the new directory only.
