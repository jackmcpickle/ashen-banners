#!/bin/sh
# app.sh [VERSION]: builds "build/Temple of the Last Bell.app". Run on a Mac.
set -e
version=${1:-0.0.0}
cd "$(dirname "$0")/.."
app="build/Temple of the Last Bell.app/Contents"
rm -rf "build/Temple of the Last Bell.app"
mkdir -p "$app/MacOS" "$app/Resources/assets"
blood pkg fetch
blood build --release game.main -o "$app/MacOS/ashen"
cp assets/*.abm assets/font.txt assets/font.r8 assets/OFL-*.txt "$app/Resources/assets/"
cp -R assets/portraits assets/ford assets/pass assets/temple assets/tiles "$app/Resources/assets/"
mkdir -p "$app/Resources/web"
cp -R web/titles "$app/Resources/web/"
cp assets/icon.icns "$app/Resources/"
cat > "$app/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Temple of the Last Bell</string>
  <key>CFBundleIdentifier</key><string>game.ashenbanners.demo</string>
  <key>CFBundleExecutable</key><string>ashen</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>15.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.action-games</string>
</dict></plist>
P
codesign --force --sign - "build/Temple of the Last Bell.app"
echo "built build/Temple of the Last Bell.app"
