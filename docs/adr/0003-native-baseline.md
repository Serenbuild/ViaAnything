# ADR-0003 · Native baseline before choosing a runtime

Only the two experimental arm64 branches use this decision. Keep the original
launcher intact as the control. Link a dependency-free Rust static library to
an AppKit executable through a fixed-width C header. Pass scalars only, with
explicit invalid results for unknown values. No cross-language heap ownership,
secret storage, sidecars or work on a timer in the app. Use a separate measurement
executable that never ships with either app.

The previous build requires Node/npm, Vite, TypeScript, Tailwind and the Tauri
toolchain. Its runtime includes React, Radix, Tauri, dialog plugin, WebKit and
an on-demand Swift helper. The exact transitive controls are package-lock.json
and src-tauri/Cargo.lock. The prototypes need Xcode tools and Rust only, with
system frameworks, no external crates or runtime helper. Xray is separately
measured, never linked or launched by these views. A smaller dependency graph
alone establishes no performance gain. Record actual process trees, build
times and footprints before deciding on further dependencies.

Keep the shared code on feat/proxy-lite and cherry-pick with -x. Do not merge
feature branches. Revisit the ABI before any session credentials cross it.
