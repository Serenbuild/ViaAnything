# 017 — Immersive macOS title bar / macOS 沉浸式标题栏 (0.1.1)

## Problem
The window used the native macOS title bar, which follows the **system** appearance. With macOS in Dark
mode and a light app theme (Rose Whisper, Fields of Light), a black strip sat above the whole interface.

## Behavior
- The main window uses `titleBarStyle: "Overlay"` with `hiddenTitle: true`. The web content fills the
  window; the native close / minimize / zoom buttons stay, drawn over the top of the sidebar. The window
  title remains `LaunchAnything` for Mission Control, the Window menu and assistive technology.
- The sidebar reserves top space so the brand never sits under the window buttons.
- Because the native bar no longer provides it, dragging is restored through `data-tauri-drag-region` on the
  sidebar and the top header (empty areas and static labels). Buttons, selects and links keep their normal
  behavior. Double-click on a drag region performs the standard zoom.
- The top header stays pinned while content scrolls, so a drag handle is always available.
- The native window appearance follows the **app** theme: `dark` for Moonlit Ink, `light` for the other
  two. This keeps the inactive window buttons and native panels legible regardless of system appearance.

## Permissions
Adds only `core:window:allow-start-dragging` and `core:window:allow-set-theme`.

## Platform scope and edge cases
- macOS only (Apple Silicon and Intel share this config). `titleBarStyle` / `hiddenTitle` are ignored by
  other platforms; the Windows branch is untouched.
- Full screen: macOS hides the window buttons; the reserved sidebar space remains.
- Vite browser preview: theme sync is skipped without the Tauri bridge.
- A failed theme sync must not break the UI; the web theme still applies.

## Known risk
While a modal editor is open, its overlay covers the drag regions, so the window cannot be dragged until
the dialog closes. Adding a drag handle inside the overlay would turn a drag into an outside click that
dismisses the form, so it is intentionally not done.

## Acceptance
- With system Dark mode and a light theme there is no dark strip above the interface.
- The window drags from the sidebar top and from the header; header controls still click.
- The brand does not overlap the window buttons at 1140×760 and at the 850×600 minimum.
- All three themes render; existing TypeScript, Vitest, Rust, launcher and bundle checks pass.

## Rollback
Revert the commit: the window config keys, the two capability entries, the drag attributes, the related CSS
and the theme sync. No stored data changes.
