#!/usr/bin/env bash
# Build both clients for this machine's system and pack them into target/dist/.
# Usage: tools/release/package.sh VERSION
set -euo pipefail

version="${1:?usage: package.sh VERSION}"
version="${version#v}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "VERSION must look like 0.1.0" >&2; exit 2; }
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

case "$(uname -s)" in
  Darwin) system=macos-universal; targets=(aarch64-apple-darwin x86_64-apple-darwin)
          export MACOSX_DEPLOYMENT_TARGET=11.0 ;;
  Linux)  system=linux-x86_64; targets=(x86_64-unknown-linux-gnu) ;;
  *) echo "unsupported system: $(uname -s)" >&2; exit 2 ;;
esac

name="NetWarsEd-$version-$system"
stage="target/dist/$name"
rm -rf "$stage"
mkdir -p "$stage"

for target in "${targets[@]}"; do
  cargo build --locked --release --target "$target" --target-dir target/release-modern --manifest-path modern/Cargo.toml
  cargo build --locked --release --target "$target" --target-dir target/release-classic -p netwars-client --bin netwars-client --features gui
done

# app NAME IDENTIFIER BINARY TARGET_DIR
app() {
  local contents="$stage/$1.app/Contents" slices=()
  mkdir -p "$contents/MacOS"
  for target in "${targets[@]}"; do slices+=("target/$4/$target/release/$3"); done
  lipo -create "${slices[@]}" -output "$contents/MacOS/$3"
  strip "$contents/MacOS/$3"
  cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>$1</string>
  <key>CFBundleIdentifier</key><string>$2</string>
  <key>CFBundleExecutable</key><string>$3</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
  # Ad-hoc signature: Apple silicon refuses unsigned code. This is not notarization.
  codesign --force --sign - "$stage/$1.app"
  codesign --verify --strict "$stage/$1.app"
}

cp LICENSE tools/release/README.txt "$stage/"
python3 tools/release/third_party_licenses.py "${targets[@]}" > "$stage/THIRD_PARTY_LICENSES.txt"

if [ "$system" = macos-universal ]; then
  app "NetWarsEd Modern" io.github.dmytro-yemelianov.netwarsed.modern netwars-modern release-modern
  app "NetWarsEd Classic" io.github.dmytro-yemelianov.netwarsed.classic netwars-client release-classic
  archive="$name.zip"
  rm -f "target/dist/$archive"
  (cd target/dist && ditto -c -k --keepParent "$name" "$archive")
else
  install -m 755 target/release-modern/x86_64-unknown-linux-gnu/release/netwars-modern "$stage/netwars-modern"
  install -m 755 target/release-classic/x86_64-unknown-linux-gnu/release/netwars-client "$stage/netwars-classic"
  strip "$stage/netwars-classic"
  archive="$name.tar.gz"
  tar -C target/dist -czf "target/dist/$archive" "$name"
fi
echo "target/dist/$archive"
