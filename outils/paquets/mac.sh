#!/usr/bin/env bash
# Paquet macOS : application universelle (Apple Silicon et Intel) dans une image disque.
# usage, sur un Mac : outils/paquets/mac.sh   →   target/paquets/Fanal-macOS.dmg
set -euo pipefail
cd "$(dirname "$0")/../.."
export MACOSX_DEPLOYMENT_TARGET=11.0
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OUT=target/paquets
APP=$OUT/dmg/Fanal.app
rm -rf "$OUT/dmg" "$OUT/icone.iconset"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$OUT/icone.iconset"

rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin --target x86_64-apple-darwin
lipo -create -output "$APP/Contents/MacOS/Fanal" target/{aarch64,x86_64}-apple-darwin/release/fanal

for n in 16 32 128 256 512; do
  sips -z $n $n outils/paquets/icone.png --out "$OUT/icone.iconset/icon_${n}x$n.png" >/dev/null
  sips -z $((n*2)) $((n*2)) outils/paquets/icone.png --out "$OUT/icone.iconset/icon_${n}x$n@2x.png" >/dev/null
done
iconutil -c icns "$OUT/icone.iconset" -o "$APP/Contents/Resources/icone.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>FANAL</string>
  <key>CFBundleExecutable</key><string>Fanal</string>
  <key>CFBundleIdentifier</key><string>jeu.fanal.app</string>
  <key>CFBundleIconFile</key><string>icone</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$V</string>
  <key>CFBundleVersion</key><string>$V</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.games</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$APP/Contents/Info.plist"
# signature locale : obligatoire sur Apple Silicon, mais ne vaut pas une notarisation Apple
codesign --force --sign - "$APP"
codesign --verify --strict "$APP"
ln -s /Applications "$OUT/dmg/Applications"
hdiutil create -volname FANAL -srcfolder "$OUT/dmg" -ov -format UDZO "$OUT/Fanal-macOS.dmg"
