# ADR-0004 · Own Xray through a pipe

The pinned Darwin Xray reads configuration until EOF, then waits for a signal.
It has no parent-death switch. The Swift process retains a separate open pipe
only during use. A small Rust child of the app owns the Xray child handle,
validates the input and reports fixed status codes. EOF also works after a
forced quit. No PID file, shell, process-name kill or credential-bearing argv.
A supervisor crash itself is a residual risk. Do not take over a surviving
process by port. Warn on conflicts. Include this process in all memory totals
and compare with standalone Xray before approval. No third-party libraries.

The C ABI additionally borrows NUL-terminated input for synchronous validation.
Swift checks for embedded NUL first. The Rust parser returns only a scalar to
the UI. Inside the supervisor it builds the flat outbound settings required by
Xray v26.12.22. The M0 fixtures now use the exact same parser and serializer.
