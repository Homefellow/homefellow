#!/bin/sh
# Run over SSH from the isolated build directory on the Mac. simctl saves
# to a file even for "-", so stream the PNG from a unique temporary folder.
set -eu
umask 077
folder=$(mktemp -d .interop.XXXXXXXX)
trap 'rm -f "$folder/simulator.png"; rmdir "$folder"' EXIT
xcrun simctl io "$1" screenshot --type=png "$folder/simulator.png" >/dev/null
test -s "$folder/simulator.png"
cat "$folder/simulator.png"
