#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release
app="dist/Paper Office.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/paper-office target/release/paper-office-hook "$app/Contents/MacOS/"
cp assets/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
cp assets/Info.plist "$app/Contents/Info.plist"
codesign --force --sign - "$app/Contents/MacOS/paper-office-hook"
codesign --force --sign - "$app"
echo "built $app"
