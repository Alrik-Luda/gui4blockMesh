#!/usr/bin/env bash
# Builds gui4blockMesh.app for macOS: one universal program for Apple Silicon (arm64) and
# Intel (x86_64) Macs, with its icon and Info.plist. Runs on a macOS runner with rustup.
#
#   .github/scripts/macos_app.sh <folder>    writes <folder>/gui4blockMesh.app
#
# The app is not signed: macOS asks once before the first start (see the README).
set -euo pipefail

out="${1:?usage: macos_app.sh <folder>}"
name=gui4blockMesh
version=$(cargo metadata --no-deps --format-version 1 |
  jq -r '.packages[] | select(.name == "gui4blockmesh") | .version')

# One program for both kinds of Mac: built per architecture, then joined by lipo.
rustup target add aarch64-apple-darwin x86_64-apple-darwin
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release --locked --target "$target"
done

app="$out/$name.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/$name" \
  "target/aarch64-apple-darwin/release/$name" \
  "target/x86_64-apple-darwin/release/$name"

# The icon: macOS wants an .icns, made by iconutil from PNGs at fixed names and sizes.
iconset=$(mktemp -d)/icon.iconset
mkdir -p "$iconset"
icons=assets/icon
cp "$icons/icon-16.png" "$iconset/icon_16x16.png"
cp "$icons/icon-32.png" "$iconset/icon_16x16@2x.png"
cp "$icons/icon-32.png" "$iconset/icon_32x32.png"
cp "$icons/icon-64.png" "$iconset/icon_32x32@2x.png"
cp "$icons/icon-128.png" "$iconset/icon_128x128.png"
cp "$icons/icon-256.png" "$iconset/icon_128x128@2x.png"
cp "$icons/icon-256.png" "$iconset/icon_256x256.png"
cp "$icons/icon-512.png" "$iconset/icon_256x256@2x.png"
cp "$icons/icon-512.png" "$iconset/icon_512x512.png"
iconutil -c icns -o "$app/Contents/Resources/$name.icns" "$iconset"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$name</string>
  <key>CFBundleDisplayName</key><string>$name</string>
  <key>CFBundleExecutable</key><string>$name</string>
  <key>CFBundleIdentifier</key><string>io.github.alrik-luda.gui4blockmesh</string>
  <key>CFBundleIconFile</key><string>$name</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
lipo -info "$app/Contents/MacOS/$name"
