# SDD 026 — Unambiguous settings, shared settings file, safe shortcuts

Status: implemented on `dev`.

## Problem

- Two proxy profiles with the same ID, from a restored or hand-edited `state.json`, were shown with the address of the last one and launched with the first. Deleting one removed both.
- Two running copies of ViaAnything each wrote their own view of the settings. The one that saved last silently removed what the other had saved. Both also used the same temporary file.
- `⌘N` in an open editor cleared the form. `⌘K` on the About page did not reach the search box. Both also reacted to `Ctrl`, which macOS uses for editing text.
- A release build that could not find its launch helper ran a program from the source folder of the machine that built it.
- "View on GitHub" did nothing, the sidebar showed a fixed `v0.1`, and an emptied port field turned into `0`.
- Three levels of secondary text were below the WCAG AA contrast of 4.5:1.
- Several development dependencies had published vulnerabilities.

## Behavior

| ID | Requirement |
|---|---|
| U-01 | After loading, every profile ID and every application ID is unique. Nothing is removed: each entry of a duplicated ID gets a new ID. |
| U-02 | An application that pointed to a duplicated profile ID has no profile until the user chooses one. Launching it is refused, since either address could be the intended one. |
| U-03 | Loading changes no file. The new IDs are stored with the next change that the user saves. |
| U-04 | A change is applied to the settings that are on disk at that moment, not to an older copy in memory. Reading and writing happen under a file lock shared by all running copies. |
| U-05 | If the file on disk has become unreadable meanwhile, nothing is written, and the window offers Retry and Back up and reset as it does at startup. If it was deleted, the settings in memory are saved again. |
| U-06 | Settings are flushed to the disk before they replace the previous file. |
| U-07 | Shortcuts need `⌘` alone. They do nothing while a dialog is open or the settings are not loaded. `⌘K` moves to the search box from every page. |
| U-08 | An open application form is not reset when the list of proxies changes. |
| U-09 | Only debug builds look for the helper in the source folder. A release build without its helper reports `helperFailed`. |
| U-10 | "View on GitHub" opens the project page in the default browser. The address is fixed in Rust; the page cannot pass one. |
| U-11 | The sidebar shows the version of the build. |
| U-12 | The port field keeps the text as typed. An empty port is refused when saving or testing. |
| U-13 | In every theme, secondary text has a contrast of at least 4.5:1 on the surfaces it is used on. |
| U-14 | The source installer checks for a running ViaAnything before it downloads or builds anything, and again before it replaces the app. After a successful installation it removes the build folders of other versions, never backups or settings. |

## Decisions

- Several copies may run at the same time, for example the installed app and `npm run dev`. That is why the settings file is shared safely instead of allowing a single instance only. It also protects edits made by hand while the app is open.
- Vite, Vitest and Tailwind CSS move to versions without published vulnerabilities (`npm audit` reports none). Vitest goes to a new major version; it is only used for tests. The CSS built with the new Tailwind CSS is the same as before.
- The file lock comes from the Rust standard library (1.89). The locked dependencies already need Rust 1.90, so `rust-version` now says so.

## Risk

- Two copies do not refresh each other's lists. A list is up to date after the next change made in that window, or after a restart.
- Launching uses the settings that the window shows. Two copies do not take turns when launching.
- A lock file `state.lock` stays beside `state.json`. It is empty and can be deleted while ViaAnything is not running.
- A window that lost its settings file to another program shows an error only when the next change is saved.

## Acceptance

- `npm run test:rust`: U-01 to U-06, with two stores that share a folder and save from several threads.
- `npm test`: U-07, U-08, U-10 to U-13 in rendered components.
- `npm run test:macos-installer-e2e`: U-14.
- A packaged release build without its helper refuses to launch while the helper still exists in the source folder (U-09).

## Rollback

Revert the commit and rebuild. The settings format is unchanged.
