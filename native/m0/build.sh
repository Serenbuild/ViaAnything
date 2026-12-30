#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
if [[ $(uname -sm) != 'Darwin arm64' || $(sw_vers -productVersion | cut -d. -f1) -lt 14 ]]; then
  echo 'Requires native macOS 14+ arm64' >&2
  exit 1
fi
export MACOSX_DEPLOYMENT_TARGET=14.0
out=native/m0/build
mkdir -p "$out"
for crate in crates/proxy-core tools/m0; do
  cargo test --locked --manifest-path "$crate/Cargo.toml"
  cargo clippy --locked --all-targets --manifest-path "$crate/Cargo.toml" -- -D warnings
  cargo build --release --locked --manifest-path "$crate/Cargo.toml" --target aarch64-apple-darwin
done
tools/m0/target/aarch64-apple-darwin/release/m0 smoke "$$" > "$out/smoke.csv"
[[ $(wc -l < "$out/smoke.csv") -eq 11 ]]
compile() {
  xcrun swiftc -O -parse-as-library -target arm64-apple-macos14.0 \
    -import-objc-header crates/proxy-core/include/ProxyCore.h \
    "$1" crates/proxy-core/target/aarch64-apple-darwin/release/libproxy_core.a -o "$2"
  [[ $(lipo -archs "$2") == arm64 ]]
}
compile native/m0/Contract.swift "$out/Contract"
"$out/Contract"
compile native/m0/App.swift "$out/Prototype"
"$out/Prototype" --self-test
