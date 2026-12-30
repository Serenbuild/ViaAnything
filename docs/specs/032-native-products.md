# SDD-032 · Native product paths (M1–M3)

Based on SDD-030 v0.4 and ADR-0003. Keep the M0 controls unchanged. Test bundles use
separate identifiers. No installation, publishing, global login item or release changes.

1. Parse bounded, session-only VLESS/Trojan TCP TLS, VMess v2 WS TLS (auto/0)
and SIP002 AES-256-GCM SS. Reject duplicates, unsupported transport/security
fields, bad host/ports and oversized input before spawning. Manual HTTPS refresh
is atomic with no redirects, credentials in storage, or scheduled work.
2. Verify the pinned Xray binary before use. A private stdin lease controls one
supervisor and one child. A bound port alone never satisfies startup. Require
both loopback listeners on the exact child, local HTTP rejection and SOCKS5
negotiation. Explicit HTTPS test reports target and elapsed time separately.
Fail closed, drain waiters, roll back failed switches once. No automatic restart.
Measure the supervisor and transient processes as part of the product.
3. Lite creates its panel on demand, provides menu actions, defaults system
proxy off. Record per-service fields before committing changes, restore only
matching fields and retain recovery state until successful. Simulate concurrent
edits, permission failure, forced quit and network changes.
4. Integrated asks on startup unless remembered. No built-in work until requested.
Keep bindings independent. Confirm disruptive operations. Validate and serialize
launches, re-check the selected endpoint, reject running bundles. Import v1 by
explicit copy only. Refuse unknown versions, broken links and duplicate IDs.
Test external checks, combined launch and bypass semantics, coalesced startup,
failed switch, repeated open/close, and removing a referenced profile.
5. Package and check arm64 only. See native/README.md for rollback and outstanding
device checks. The two processes must disappear within five seconds of disconnect.
Do not mark performance, routing, multi-instance, recovery or soak tests as passed
from a successful build.
