# 018 — One mark for the app icon and sidebar / 应用图标与左上角图标统一 (0.1.2)

## Problem
The application icon (an arc with a misaligned arrow) and the sidebar brand symbol (a Lucide network glyph)
were two unrelated drawings, and neither matched the other Seren apps.

## Behavior
- The mark is **独行 / Lone dot**: a 3×3 formation whose top-right dot has left it. It stands for freedom and
  independence.
- Rose gradient `#F0789E → #C21240`, the same as TransToAny and ToDoAnything, on the macOS icon grid
  (824 pt tile on a 1024 pt canvas). Side margin inside the tile is about 21%.
- `src-tauri/icons/icon.svg` is the single source: the bundle icons are generated from it and the sidebar
  inlines that same file.
- The sidebar wordmark reads `LaunchAnything`, capitalised like the product name.
- The sidebar mark follows the theme like the rest of the brand colours; in the default rose theme it matches
  the Dock icon, which stays rose. The wordmark is 18 px to balance the 40 px mark.
- `prepare-macos.sh` regenerates the bundle icons when `icon.svg` is newer than `icon.icns`; before, an
  existing checkout kept shipping the old icon.

## Known limitation
At 16 px the nine dots blur together. Dock, Launchpad and the sidebar use larger sizes.

## Acceptance
- The installed app's `icon.icns` and the sidebar show the same mark; the sidebar recolours per theme.
- TypeScript, Vitest, Rust, launcher, installer and bundle checks pass.

## Rollback
Revert the commit and rebuild after deleting the generated `src-tauri/icons/icon.icns`. No data changes.
