# SDD 022 — Translated errors that say what to do next

Status: implemented on `fix/confirm-input-and-settings-recovery`, on top of SDD-021.

## Problem

Rust and the Swift helper returned English sentences that the UI showed as they were, also in Chinese. Most named the failure without saying how to solve it. Client-side validation was translated by looking up the English sentence, so changing one word silently fell back to English.

## Behavior

| ID | Requirement |
|---|---|
| E-01 | Native errors cross IPC as `{ code, detail, path }`. `code` is stable and machine-readable; `detail` is optional technical text from the operating system or a parser. |
| E-02 | Every code has a Chinese and an English message that says what happened and what the user can do. Switching the language also changes an error banner that is already open. |
| E-03 | `detail` is shown separately, labelled as technical detail, and never replaces the message. It may stay in English or in the system language. |
| E-04 | An error without a known code (Tauri, a plugin) gets a translated general message with the original text as detail. |
| E-05 | The Swift helper reports codes too, so "already running" is translated like any other error. Its exit codes do not change. |
| E-06 | Port-test and launch results return data only; the UI owns the wording, including the limits of what was measured. |
| E-07 | Client-side validators return message keys, checked at compile time. |
| E-08 | An error about the settings also carries `path`: the file, or the folder when the old settings could not be copied. The banner and the toast show it, so the user can find, repair or keep the file. Added on `dev`. |

Rust, TypeScript and the shared list `src/lib/fixtures/errorCodes.json` must name the same codes; tests on both sides fail otherwise.

## Risk

- Messages must not suggest starting the app without its proxy, turning off Gatekeeper, or that a reachable port proves routing.
- The helper and the app are always bundled together, so their protocol can change in one step. An unknown helper code is treated as a refused launch.
- Settings schema and permissions do not change.

## Acceptance

- `npm test`: every code has both translations; launch, port-test and settings errors appear in the selected language.
- `npm run test:rust`: the codes match the shared list; validators, the store, the deletion rules and helper replies give the expected code.
- `npm run test:macos-launch`: the real helper returns the expected codes for a missing app, an app without an identifier, an app that is already running and an invalid request.

## Rollback

Revert the commit and rebuild; no stored data is involved.
