#!/bin/sh
# Builds the iOS/iPadOS asset catalog from the canonical rendered crane brand assets (assets/brand/rendered/):
#   - AppIcon (iOS 18 Light, Dark, and Tinted 1024x1024 opaque RGB PNGs)
#   - LaunchCrane (@1x/@2x/@3x transparent crane mark for UILaunchScreen)
#   - Night color (#1A2150)
# Runs on macOS; called by apps/ios/build.sh and apps/ios/scripts/release-mac.sh.
set -eu
app=$(cd "$(dirname "$0")/.." && pwd)
cat="$app/Generated/Assets.xcassets"
brand="$app/../../assets/brand/rendered"
rm -rf "$cat"
mkdir -p "$cat/AppIcon.appiconset" "$cat/LaunchCrane.imageset" "$cat/ShareIcon.imageset" "$cat/Night.colorset"
printf '{"info":{"version":1,"author":"xcode"}}\n' > "$cat/Contents.json"

cp "$brand/ios-icon-light.png" "$cat/AppIcon.appiconset/icon-light.png"
cp "$brand/ios-icon-dark.png" "$cat/AppIcon.appiconset/icon-dark.png"
cp "$brand/ios-icon-tinted.png" "$cat/AppIcon.appiconset/icon-tinted.png"
cat > "$cat/AppIcon.appiconset/Contents.json" <<'JSON'
{
  "images": [
    {
      "filename": "icon-light.png",
      "idiom": "universal",
      "platform": "ios",
      "size": "1024x1024"
    },
    {
      "appearances": [
        {
          "appearance": "luminosity",
          "value": "dark"
        }
      ],
      "filename": "icon-dark.png",
      "idiom": "universal",
      "platform": "ios",
      "size": "1024x1024"
    },
    {
      "appearances": [
        {
          "appearance": "luminosity",
          "value": "tinted"
        }
      ],
      "filename": "icon-tinted.png",
      "idiom": "universal",
      "platform": "ios",
      "size": "1024x1024"
    }
  ],
  "info": {
    "author": "xcode",
    "version": 1
  }
}
JSON

cp "$brand/ios-launch-crane-1x.png" "$cat/LaunchCrane.imageset/crane.png"
cp "$brand/ios-launch-crane-2x.png" "$cat/LaunchCrane.imageset/crane@2x.png"
cp "$brand/ios-launch-crane-3x.png" "$cat/LaunchCrane.imageset/crane@3x.png"
cat > "$cat/LaunchCrane.imageset/Contents.json" <<'JSON'
{
  "images": [
    { "filename": "crane.png", "idiom": "universal", "scale": "1x" },
    { "filename": "crane@2x.png", "idiom": "universal", "scale": "2x" },
    { "filename": "crane@3x.png", "idiom": "universal", "scale": "3x" }
  ],
  "info": {
    "author": "xcode",
    "version": 1
  }
}
JSON

# Square crane icon for Messages / Mail invite link previews (LPLinkMetadata).
cp "$brand/play-icon-512.png" "$cat/ShareIcon.imageset/share.png"
cat > "$cat/ShareIcon.imageset/Contents.json" <<'JSON'
{
  "images": [
    { "filename": "share.png", "idiom": "universal" }
  ],
  "info": {
    "author": "xcode",
    "version": 1
  }
}
JSON

# Night, #1A2150, in both modes.
printf '{"colors":[{"color":{"color-space":"srgb","components":{"red":"0x1A","green":"0x21","blue":"0x50","alpha":"1.000"}},"idiom":"universal"}],"info":{"version":1,"author":"xcode"}}\n' \
    > "$cat/Night.colorset/Contents.json"
