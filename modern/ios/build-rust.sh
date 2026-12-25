#!/bin/bash
# Xcode build phase: compile the game with Cargo and use it as the app's executable.
set -euo pipefail
cd "$SRCROOT/.."

case "$PLATFORM_NAME/$ARCHS" in
  iphoneos/arm64) target=aarch64-apple-ios platform=ios ;;
  iphonesimulator/arm64) target=aarch64-apple-ios-sim platform=ios-simulator ;;
  *) echo "error: unsupported platform $PLATFORM_NAME $ARCHS" >&2; exit 1 ;;
esac
if [ "$CONFIGURATION" = Debug ]; then profile=dev dir=debug; else profile=release dir=release; fi

# Apps marked as built with the iOS 27 SDK must use UIKit scenes, which winit 0.30
# does not support: UIKit stops them at launch. Mark the binary with an older SDK.
sdk="-Clink-arg=-Wl,-platform_version,$platform,$IPHONEOS_DEPLOYMENT_TARGET,18.0"

# Build scripts run on the Mac, so Xcode's iOS settings and tools must not reach them.
env -i HOME="$HOME" DEVELOPER_DIR="$DEVELOPER_DIR" \
  PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
  ${CARGO_HOME:+CARGO_HOME="$CARGO_HOME"} ${RUSTUP_HOME:+RUSTUP_HOME="$RUSTUP_HOME"} \
  IPHONEOS_DEPLOYMENT_TARGET="$IPHONEOS_DEPLOYMENT_TARGET" RUSTFLAGS="$sdk" \
  cargo build --locked --profile "$profile" --target "$target" --target-dir target/ios

mkdir -p "$(dirname "$TARGET_BUILD_DIR/$EXECUTABLE_PATH")"
install -m 755 "target/ios/$target/$dir/netwars-modern" "$TARGET_BUILD_DIR/$EXECUTABLE_PATH"
