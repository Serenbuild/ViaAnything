# SDD 021 — Delete confirmation, form input and settings recovery

Status: implemented on `fix/confirm-input-and-settings-recovery`, based on main 16402d8a726cedbaf34d1b31cd369b532569bd21.

## Problems

1. **Deleting never asked.** `tauri-plugin-dialog` replaces `window.confirm` with an async function. Its Promise is always truthy, so `if (!window.confirm(...))` never stopped anything, and the capability does not allow the message dialog either. One click deleted an application or proxy.
2. **Bypass hosts could not be typed.** Every keystroke split and re-joined the list, which removed the comma just typed.
3. **Damaged settings crashed the app.** A load error in Tauri's setup hook panics, so the user never saw that the file was preserved, on every start.
4. **Names were limited in bytes.** 24 Chinese characters were rejected as "1–70 characters".
5. **`127.0.0.1:7890` was accepted as a host**, as were `a,b`, `a;b` and `[::1`; the only later symptom was a DNS error.

## Behavior

| ID | Requirement |
|---|---|
| R-01 | Removing an application or proxy opens an in-app, bilingual `alertdialog`. Nothing is deleted until the user confirms. Cancel has the initial focus; Escape and the close button cancel. |
| R-02 | The bypass field keeps the text as typed. It is split on commas, trimmed and stripped of empty items only for saving and port tests. |
| R-03 | The window always opens. Load and migration errors are returned by `load_state` and shown in the existing banner. Retry reads the file again, so a repaired file loads without a restart. |
| R-04 | While settings are not loaded, every write is refused, so the file on disk is never replaced by an empty state. |
| R-05 | "Back up and reset" asks first, copies the file to `state.damaged-<unix time>.json` in the same directory, then writes the defaults. It never overwrites an earlier backup, changes nothing if the backup fails, and is refused when settings loaded correctly. |
| R-06 | Names and IDs are limited to 70/100 Unicode characters in both the UI and Rust. |
| R-07 | A host is an IPv4 address, an IPv6 address (brackets optional), or an ASCII host name with labels of 1–63 letters, digits, `-` or `_`. UI and Rust share one table of test cases, `src/lib/fixtures/hosts.json`; Rust stays authoritative. |

The JSON schema stays at version 1. No new permission, network access or runtime dependency. `jsdom` and Testing Library are added for tests only.

## Risk and edge cases

- Stricter hosts: shorthand IPv4 (`127.1`), IPv6 zone IDs (`fe80::1%en0`) and non-ASCII names are now rejected. A saved profile that uses one still loads and is listed, but must be edited before it can be tested or used. Use the full address or the punycode name.
- A file written by a newer version is also "not loaded". Reset keeps it as the backup, so returning to the newer version only needs the file to be renamed.
- Reset after a failed migration writes defaults without touching the old LaunchAnything directory; the migration is then not attempted again.
- macOS only; Windows has no released build. Nothing here is architecture-specific.

## Acceptance

- `npm test` covers R-01, R-02, R-03, R-05, R-06 and R-07 through rendered components and validators.
- `npm run test:rust` covers R-03 to R-07.
- Manual, on a Mac: start with a damaged `state.json`; the window opens with the banner, and reset leaves the original bytes in the backup.

## Rollback

Revert the commit and rebuild. The settings format is unchanged. Backups stay beside `state.json` and can be renamed back.
