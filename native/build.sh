#!/bin/bash
# Usage: bash native/build.sh /absolute/path/to/Xray-macos-arm64-v8a.zip
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $(uname -sm) != 'Darwin arm64' || $(sw_vers -productVersion | cut -d. -f1) -lt 14 ]]; then
  echo 'Requires macOS 14+ Apple Silicon' >&2
  exit 1
fi
export MACOSX_DEPLOYMENT_TARGET=14.0
archive=${1:?Expected an absolute Xray archive path}
bash tools/m0/check-xray.sh "$archive"
case "$(cat native/product/variant)" in
  lite) name=ViaLite; id=dev.serenbuild.vialite.test; agent=true ;;
  integrated) name=ViaIntegrated; id=dev.serenbuild.viaintegrated.test; agent=false ;;
  *) exit 1 ;;
esac
out=native/build
mkdir -p "$out"
stage=$(mktemp -d "$out/stage.XXXXXXXX")
app="$stage/$name.app"
bin="$app/Contents/MacOS"
resources="$app/Contents/Resources"
mkdir -p "$bin" "$resources"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$id</string>
<key>CFBundleExecutable</key><string>$name</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>LSUIElement</key><$agent/>
<key>NSHighResolutionCapable</key><true/>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
EOF
plutil -lint "$app/Contents/Info.plist"
core=crates/proxy-core
cargo build --manifest-path "$core/Cargo.toml" --target aarch64-apple-darwin --release --locked
release="$core/target/aarch64-apple-darwin/release"
cp "$release/via-guard" "$bin/via-guard"
/usr/bin/unzip -p "$archive" xray > "$bin/xray"
/usr/bin/unzip -p "$archive" LICENSE > "$resources/Xray-LICENSE"
chmod 755 "$bin/xray"
cp LICENSE "$resources/ViaAnything-LICENSE"
cp native/README.md "$resources/Testing.md"
git rev-parse HEAD > "$resources/commit.txt"
# Preserve the upstream Xray signature and hash. No re-signing of nested executables.
digest=$(shasum -a 256 "$bin/via-guard" | cut -d' ' -f1)
printf 'let guardSHA = "%s"\n' "$digest" > "$stage/Pins.swift"
xcrun swiftc -O -parse-as-library -target arm64-apple-macos14.0 \
  -import-objc-header "$core/include/ProxyCore.h" \
  native/shared/*.swift native/product/*.swift "$stage/Pins.swift" \
  "$release/libproxy_core.a" -o "$bin/$name"
for file in "$bin/"*; do
  [[ $(lipo -archs "$file") == arm64 ]]
done
codesign --force --sign - "$app"
codesign --verify --strict "$app"
[[ $(shasum -a 256 < "$bin/xray") == '382a6da7ba6f36ae88bc2e44bc72d2cf2d22c5f8d18e5f7473bc8121b214afad  -' ]]
"$bin/$name" --self-test
"$bin/$name" --core-smoke
mkdir -p "$out/artifacts"
zip="$name-arm64-TEST.zip"
ditto -c -k --keepParent "$app" "$out/artifacts/$zip"
(cd "$out/artifacts" && shasum -a 256 "$zip" > "$zip.sha256")
echo "$app"
