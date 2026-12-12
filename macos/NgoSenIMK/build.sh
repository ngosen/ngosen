#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
RUST_CRATE="$ROOT_DIR/macos/ngosen-macos-core"
IMK_DIR="$ROOT_DIR/macos/NgoSenIMK"
APP_DIR="$IMK_DIR/build/NgoSen.app"

cargo build --manifest-path "$RUST_CRATE/Cargo.toml" --target x86_64-apple-darwin --release

mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources/data"
cp "$IMK_DIR/Info.plist" "$APP_DIR/Contents/Info.plist"

swiftc \
  -target x86_64-apple-macosx13.0 \
  -import-objc-header "$IMK_DIR/Bridging-Header.h" \
  -L "$RUST_CRATE/target/x86_64-apple-darwin/release" \
  -lngosen_macos_core \
  -framework Cocoa \
  -framework InputMethodKit \
  "$IMK_DIR/main.swift" \
  "$IMK_DIR/NgoSenInputController.swift" \
  -o "$APP_DIR/Contents/MacOS/NgoSen"

codesign --force --deep --sign - "$APP_DIR"

echo "Built $APP_DIR"
