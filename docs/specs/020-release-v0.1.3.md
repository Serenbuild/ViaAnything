# SDD 020 — v0.1.3 unsigned Pre-release

## Problem
The only public download is v0.1.0, still named LaunchAnything. Current `main` is 0.1.3 with the new name, icon and title bar. The release workflow reads `docs/releases/v0.1.0.md` regardless of the tag, and the preview workflows name their artifacts v0.1.0.

## Scope
- Release notes come from `docs/releases/<tag>.md`; the draft workflow fails before building if it is missing.
- Preview artifact names follow the package version.
- Publish `v0.1.3` from `main` as an **unsigned, unnotarized Pre-release** with arm64 and x86_64 DMG + app ZIP, `SHA256SUMS.txt` and `BUILD_INFO_x86_64.txt`. Both architectures must come from the same commit.
- README download links move to v0.1.3 only after the assets are public.

- Ad-hoc sign the whole bundle (`signingIdentity: "-"`, hardened runtime off) so resources are sealed. v0.1.0 and the first 0.1.3 draft carried only the linker signature, which fails `codesign --verify` ("code has no resources but signature indicates they must be present"). Every packaging workflow verifies the seal.

Developer ID signing, notarization, Windows builds and runtime changes are out of scope.

## Risk
- Intel is built and statically checked on an Intel runner but not run on real Intel hardware; the notes say so.
- Unsigned builds trigger Gatekeeper warnings.

## Acceptance
- `npm run test:release-contract` passes.
- `codesign --verify --deep --strict` passes for the app in every DMG and ZIP.
- Release is `prerelease=true`, `draft=false`; every asset matches `SHA256SUMS.txt`.
- Each DMG contains `ViaAnything.app`, version 0.1.3, identifier `dev.serenbuild.viaanything`, with main binary and helper of the named architecture.

## Rollback
Turn the release back into a draft or delete it; v0.1.0 stays available. Never replace assets under the same tag without saying so.
