# Architecture and security notes

```mermaid
flowchart LR
  A[React + shadcn UI] -->|Tauri invoke IPC| B[Rust commands]
  B --> C[Schema / persistence]
  B --> D[TCP endpoint check]
  B --> E[Launch plan builder]
  E -->|JSON over stdin| F[Bundled Swift helper]
  F -->|NSWorkspace.OpenConfiguration| G[macOS LaunchServices]
  G --> H[Selected .app process]
```

## Ownership

- **React:** edit and inspect saved state, keyboard navigation, error/empty/loading states; cannot run arbitrary system commands.
- **Rust:** validates paths, hostnames, ports and profile associations; performs atomic local JSON persistence and TCP reachability; builds explicit env/argv structures.
- **Swift helper:** small non-sandboxed AppKit executable compiled locally with `xcrun swiftc` and bundled as a resource; accepts only the validated launch plan on stdin; checks running bundle ID; calls `NSWorkspace.shared.openApplication(at:configuration:completionHandler:)` and replies with a PID or an error code.
- **Proxy client:** external dependency owned by user; ViaAnything never starts, stops or replaces it.

## Trust boundaries

| Boundary | Protection |
|---|---|
| Browser/WebView → native | Explicit, small Tauri command list; no shell plugin or arbitrary filesystem API. |
| Editable config → OS process | Validate absolute `.app` path, canonicalize, serialize JSON; no shell expansions. |
| App starts → routing claims | Report PID and launch confirmation only. Do not claim proxy enforcement. |
| Release bundle → launch helper | Only the helper inside the bundle is run. Debug builds may also use the source folder. |
| Frontend → browser | One command opens the project page. Its address is a constant in Rust. |
| Frontend → persisted file | Rust owns the state lock, schema version and atomic replacement. |
| Proxy connectivity → routing | Reachability is TCP-only. App may still bypass the endpoint. |

### Distribution note

Do not enable App Sandbox: Apple explicitly ignores `NSWorkspace.OpenConfiguration.environment` for sandboxed callers. The helper should be shipped inside the signed app bundle; notarization and hardened runtime compatibility should be validated as a separate release task before public distribution. This app does not install a privileged daemon and does not modify `/etc`, network interfaces or global proxy settings.

### Errors

Rust and the Swift helper report a stable code plus optional technical detail and file location, never a sentence for the user. The UI maps each code to a Chinese and an English explanation that says what to do next (`src-tauri/src/error.rs`, `src/lib/errors.ts`, SDD-022).

### Slow work

`test_proxy` and `launch_app` run on background threads with time limits, so the window stays responsive. Launches take turns: two at once could both find the target app "not running". The UI keeps port-test results by `host:port`, not by profile (SDD-024). All other commands are short and run on the main thread.

### Supported systems

macOS 14 or later, because the interface runs in the WebKit that ships with macOS (ADR-0002).

### Data file

`app.path().app_config_dir()/state.json`, platform-selected user app config directory. No secrets are stored. A file that is damaged or has an unknown schema version is left untouched: the window opens with the error, all writes are refused, and the user can retry after a repair or run `reset_settings`, which copies the file to `state.damaged-<unix time>.json` before writing the defaults (SDD-021). Duplicated IDs are separated after loading; an application that pointed to one of them has to be given a proxy again before it can be launched (SDD-026).

Every change is applied to the file as it is at that moment, under a lock on `state.lock` that all running copies of the app share. The new content is flushed to a temporary file and then moved into place.
