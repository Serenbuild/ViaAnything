# Launch consistency and bounded resolution

Before launching, read the current state under the same lock used by writers.
Missing entries, damaged files and unavailable locks must stop launches before TCP checks.
Consistency is guaranteed at the read boundary. No lock is held over network I/O.
At most four resolver workers may remain outstanding even after callers time out.
Saturation must fail closed and recovery must not require restarting the app.
Run the two-store and admission tests plus macOS CI. Revert this patch and use
one instance if a regression occurs.
