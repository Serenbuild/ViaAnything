# Installer provenance

On macOS, a full commit supplied to --ref must match the resolved SHA before
source extraction. A caller may also set VIA_SOURCE_SHA256 to the independently
verified SHA-256 of the codeload archive. Reject malformed or mismatched values.
Disallow non-HTTPS redirects and curl configuration from the caller's home.
Do not execute a downloaded rustup shell script. Use the architecture-specific
rustup-init binary after verifying its distribution checksum. This detects
corruption, but the checksum has the same publisher. --yes still authorizes
network builds, not offline installation. Revert this patch if toolchain
bootstrapping breaks. Run installer fixtures and the existing macOS CI.
