#!/bin/sh
# Builds the macOS asset catalog (squircle-padded crane AppIcon, Night color, and the AccentColor the system's own
# controls take: MacPalette.controlOn, night in light and a lifted slate navy in dark) from assets/brand/rendered/.
# Runs on macOS; called by apps/macos/scripts/build-ffi.sh.
set -eu
app=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$app/Generated"
work=$(mktemp -d "$app/Generated/.assets.XXXXXX")
trap 'rm -rf "$work"' EXIT
cat="$work/Assets.xcassets"
brand="$app/../../assets/brand/rendered"
src="$brand/macos-icon-1024.png"
mkdir -p "$cat/AppIcon.appiconset" "$cat/Night.colorset" "$cat/AccentColor.colorset"
printf '{"info":{"version":1,"author":"xcode"}}\n' > "$cat/Contents.json"

for px in 16 32 64 128 256 512; do
    sips -s format png -z "$px" "$px" "$src" --out "$cat/AppIcon.appiconset/icon_${px}.png" >/dev/null
done
cp "$src" "$cat/AppIcon.appiconset/icon_1024.png"

cat > "$cat/AppIcon.appiconset/Contents.json" <<'JSON'
{
  "images": [
    { "filename": "icon_16.png",   "idiom": "mac", "scale": "1x", "size": "16x16" },
    { "filename": "icon_32.png",   "idiom": "mac", "scale": "2x", "size": "16x16" },
    { "filename": "icon_32.png",   "idiom": "mac", "scale": "1x", "size": "32x32" },
    { "filename": "icon_64.png",   "idiom": "mac", "scale": "2x", "size": "32x32" },
    { "filename": "icon_128.png",  "idiom": "mac", "scale": "1x", "size": "128x128" },
    { "filename": "icon_256.png",  "idiom": "mac", "scale": "2x", "size": "128x128" },
    { "filename": "icon_256.png",  "idiom": "mac", "scale": "1x", "size": "256x256" },
    { "filename": "icon_512.png",  "idiom": "mac", "scale": "2x", "size": "256x256" },
    { "filename": "icon_512.png",  "idiom": "mac", "scale": "1x", "size": "512x512" },
    { "filename": "icon_1024.png", "idiom": "mac", "scale": "2x", "size": "512x512" }
  ],
  "info": { "author": "xcode", "version": 1 }
}
JSON

printf '{"colors":[{"color":{"color-space":"srgb","components":{"red":"0x1A","green":"0x21","blue":"0x50","alpha":"1.000"}},"idiom":"universal"}],"info":{"version":1,"author":"xcode"}}\n' \
    > "$cat/Night.colorset/Contents.json"

# The app's accent (MacPalette.controlOn): what a checkbox, a radio, a switch, the sidebar's selection and a focus
# ring take where the person keeps the system's multicolour accent.
cat > "$cat/AccentColor.colorset/Contents.json" <<'JSON'
{
  "colors": [
    { "color": { "color-space": "srgb", "components": { "red": "0x1A", "green": "0x21", "blue": "0x50", "alpha": "1.000" } },
      "idiom": "universal" },
    { "appearances": [{ "appearance": "luminosity", "value": "dark" }],
      "color": { "color-space": "srgb", "components": { "red": "0x77", "green": "0x83", "blue": "0xB4", "alpha": "1.000" } },
      "idiom": "universal" }
  ],
  "info": { "author": "xcode", "version": 1 }
}
JSON

# Keep Xcode's input timestamps stable when the rendered catalog is unchanged.
rsync -rc --delete "$cat" "$app/Generated/"
