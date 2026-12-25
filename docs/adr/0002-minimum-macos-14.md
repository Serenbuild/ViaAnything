# ADR-0002: Require macOS 14

Status: Accepted (2026-12-24)

## Context

The app declared macOS 12. Its interface runs in the WebKit that ships with macOS, and an older system does not get a newer one. macOS 12.0–12.2 has Safari 15.0–15.3, without `crypto.randomUUID()`, `structuredClone()` and CSS cascade layers, so the window stayed blank. Tailwind CSS 4 supports Safari 16.4 and later, which is macOS 13.3. CI and the maintainer's Mac run current systems only, so older ones were claimed but never tested.

## Decision

The minimum is macOS 14 (Safari 17) on Apple Silicon and Intel. The app bundle, the Swift helper, the source installer and the documentation all state it.

## Alternatives

- Replace the two JavaScript APIs and keep macOS 12: the layout would still be broken below macOS 12.3, and unsupported by Tailwind below 13.3.
- macOS 13.3: the lowest version that the toolchain supports, but still one that nobody tests here.

## Consequences

macOS 12 and 13 users stay on v0.1.3. Settings are not affected. Raising a dependency's browser requirement above Safari 17 needs a new decision.
