# SDD 024 — Responsive checks and launches, current results

Status: implemented on `dev`.

## Problem

- Testing a port and launching an app ran on the main thread. A slow name server, several silent addresses or a slow LaunchServices reply froze the window. Name resolution had no time limit, and neither had waiting for the helper process.
- A proxy card kept the result of an earlier test after its host or port changed, and after a new test failed with an error.
- One value stood for "the item being tested" and one for "the item being launched", so a second operation hid the first.

## Behavior

| ID | Requirement |
|---|---|
| R-01 | `test_proxy` and `launch_app` run off the main thread. The window can be moved and used meanwhile. |
| R-02 | A port check ends within 8 seconds: at most 5 for the name, then at most 3 for all addresses together. |
| R-03 | A helper that has not replied after 35 seconds is stopped and collected, and reported as a launch that was not confirmed. The helper itself gives up after 30. |
| R-04 | Launches run one after another, from the port check to the reply. Two at once could both find the app "not running" and start it twice. |
| R-05 | A result belongs to the tested `host:port`. A card shows a result only for its current address, whatever order replies arrive in. |
| R-06 | Starting a test removes the old result. A test that ends with an error leaves none. |
| R-07 | Each test and each launch has its own progress state. |
| R-08 | A result message names the address that was tested, since the form or the profile may have changed meanwhile. |

## Risk

- A stopped name lookup leaves a thread waiting until macOS gives up on it. It holds no lock and its answer is ignored.
- A second launch waits for the first. This was already so when both used the main thread.
- The rule that an unreachable proxy stops the launch does not change; the launch still runs its own check.

## Acceptance

- `npm run test:rust`: time limits, an expired deadline, a silent helper that is stopped and collected, work that runs on another thread, launches that never overlap.
- `npm test`: R-05 to R-08 with replies in every order.
- In the packaged app, `load_state` answers at once while a port check is waiting.

## Rollback

Revert the commit and rebuild. No stored data is involved.
