#!/bin/sh
# Builds cairn Notifier.app, the macOS helper that posts cairn's notifications, into target/notifier.
set -eu
[ "$(uname)" = Darwin ] || exit 0
root=$(cd "$(dirname "$0")/.." && pwd)
app="$root/target/notifier/cairn Notifier.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$root/assets/macos/notifier/Info.plist" "$app/Contents/"
cp "$root/assets/logo/cairn.icns" "$app/Contents/Resources/"
swiftc -O -o "$app/Contents/MacOS/cairn-notifier" "$root/assets/macos/notifier/main.swift"
codesign --force -s - "$app"
