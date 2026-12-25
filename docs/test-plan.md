# TDD validation & release checklist

## Automated

| Test group | Command | Coverage |
|---|---|---|
| TS validation and helper formatting | `npm test` | Port, host, bypass, absolute `.app` path, display output. |
| Rendered UI behavior | `npm test` | Confirmation before deleting, settings recovery, the bypass and port fields, shortcuts, the theme menu, changes made by another copy of the app, and port-test results and progress with replies in any order, in jsdom with a mocked IPC bridge. |
| Translated errors | `npm test`, `npm run test:rust`, `npm run test:macos-launch` | Same codes in Rust, TypeScript and the Swift helper; every code explained in both languages. |
| TS strict types | `npm run typecheck` | Props, JSON DTOs, state flow. |
| Rust pure unit tests | `npm run test:rust` | Unreadable settings, duplicated IDs, two stores that share one file, where the helper is looked for, reset backups, time limits, launches that take turns, a silent helper, legacy migration, SSRF-like host/path rejection, launch args and SOCKS5 DNS notation. |
| Rust lint | `npm run lint:rust` | Clippy with warnings as errors. |
| Source installer | `npm run test:macos-installer`, `npm run test:macos-installer-e2e` | Refusals before any download, checksums, backup of the previous app, untouched settings, removal of old build folders; with stand-ins for the network and native tools. |
| macOS helper compile | `npm run prepare:macos` | Swift/AppKit compile + app icons. |
| Native LaunchServices fixture | `npm run test:macos-launch` | Actual target environment/arguments with poisoned parent proxies; HTTP, SOCKS5 and Chromium-only. Requires a macOS GUI session; skipped on other OSes. |
| Release, version and dependency contract | `npm run test:release-contract` | Separate build and publish permissions, publish steps with a stand-in for `gh`, pinned actions, matching lock files, supported macOS version. |
| Frontend bundle | `npm run web:build` | React/Vite output and toolchain. |

## Manual acceptance on a Mac (required before release)

- [ ] Clone, `npm ci`, `npm run dev` opens a stable interactive window.
- [ ] Add/edit/delete profile; state survives quit and restart.
- [ ] Delete an app and a proxy: nothing is removed until the in-app dialog is confirmed.
- [ ] Start with a damaged `state.json`: the window opens with the reason and the location of the file; reset keeps the original bytes in `state.damaged-*.json`.
- [ ] In Chinese and in English: launch with the proxy stopped, and launch an app that is already running; each message says what to do next.
- [ ] Choose `.app` using native file chooser; if app bundles appear as directories, enter absolute path manually.
- [ ] Add/edit/remove app; original `.app` remains untouched.
- [ ] Start local HTTP test proxy, test TCP endpoint, launch an env-aware app; confirm PID.
- [ ] Start SOCKS5 listener, validate env and Chromium scenarios with compatible real targets.
- [ ] Test a proxy whose host does not answer: the window can be moved and used meanwhile.
- [ ] Test a proxy, then change its port: the card shows no result for the new address.
- [ ] Open the app on macOS 14; on macOS 13 the system refuses to open it.
- [ ] Stop listener: verify fail-closed and no target app start.
- [ ] Keep selected app running: verify explicit rejection and no success notification.
- [ ] For each supported target app, independently verify proxy exit IP and DNS; document apps that ignore settings.
- [ ] Verify keyboard shortcuts and accessible focus in dialogs: `⌘N` in an open form changes nothing, `⌘K` works from every page.
- [ ] "View on GitHub" opens the default browser.
- [ ] Open two copies (`open -n`), save a proxy in each: after a restart both are there.
- [ ] Build `.app` and `.dmg`, verify resource helper exists and is executable inside bundle.
- [ ] Validate Apple Silicon and Intel behavior, code-signing and notarization before distribution.

## Quality gates

A green CI is necessary but not sufficient for claims about app traffic routing. Mac runtime and each target app's actual networking require separate smoke tests. Preserve failing reproducible cases as tests where deterministic.

## Proxy compatibility regression (SDD-005)

- Before the fix, native Chromium and empty HTTP bypass fixtures failed because
  parent proxy values reached the target; explicit SOCKS5 configuration passed.
- Before implementation, the new bilingual compatibility notice tests failed.
  TSX discovery is now included, also enabling the existing language-switch tests.
- Rust's six protocol/mode combinations preserve socks5h environment values and
  socks5 Chromium flags; native tests cover their propagation separately.
- Isolated Electron `session.setProxy` smoke result on the user's M5: socks5h
  produced ERR_NO_SUPPORTED_PROXIES; socks5 and HTTP produced 204. This does not
  exercise the authenticated Agent API.
- Follow [Antigravity diagnostics](antigravity-proxy.md) for the remaining real
  Agent acceptance. Never substitute updater success for Agent success.
