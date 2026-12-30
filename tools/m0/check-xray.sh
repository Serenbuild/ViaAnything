#!/bin/bash
# Accept an operator-supplied archive. No downloads, installation or listeners.
set -euo pipefail
cd "$(dirname "$0")/../.."
if [[ $(uname -sm) != 'Darwin arm64' || $(sw_vers -productVersion | cut -d. -f1) -lt 14 ]]; then
  echo 'Requires native macOS 14+ arm64' >&2
  exit 1
fi
[[ $# == 1 && $1 == /* && -f $1 ]] || { echo 'Expected absolute archive path' >&2; exit 2; }
# https://github.com/XTLS/Xray-core/releases/download/v26.12.22/Xray-macos-arm64-v8a.zip
archive=c3557df4142391c5d10e9f05ef35bd7ed5ea0bb6e6d847eeb03ec350db2f130d
binary=382a6da7ba6f36ae88bc2e44bc72d2cf2d22c5f8d18e5f7473bc8121b214afad
[[ $(shasum -a 256 < "$1") == "$archive  -" ]] || { echo 'Archive digest mismatch' >&2; exit 1; }
umask 077
tmp=$(mktemp -d)
trap 'rm -f "$tmp/xray"; rmdir "$tmp"' EXIT
/usr/bin/unzip -p "$1" xray > "$tmp/xray"
[[ $(shasum -a 256 < "$tmp/xray") == "$binary  -" ]] || { echo 'Binary digest mismatch' >&2; exit 1; }
[[ $(/usr/bin/lipo -archs "$tmp/xray") == arm64 ]] || { echo 'Architecture mismatch' >&2; exit 1; }
chmod 700 "$tmp/xray"
cargo build --release --locked --manifest-path crates/proxy-core/Cargo.toml --example fixture
for name in vless vmess trojan shadowsocks; do
  crates/proxy-core/target/release/examples/fixture "$name" | "$tmp/xray" run -test -format json -config stdin:
  echo "$name: configuration accepted"
done
