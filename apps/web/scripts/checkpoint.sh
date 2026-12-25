#!/usr/bin/env bash
# Promote a checked build without disturbing an existing review session.
set -euo pipefail
cd "$(dirname "$0")/.."
build=${BUILD_DIR:-dist}
test -s "$build/core.wasm" && test -s "$build/main.js" || exit 1
mkdir -p preview
next=$(mktemp -d "$PWD/preview/version.XXXXXX")
cp -r "$build" "$next/app"
cp "${CLIENT_RECORD:-.build/client.json}" "$next/client.json"
node --input-type=module - "$next" <<'JS'
import { retained } from './scripts/upgrade-state.mjs'
await retained(process.argv[2] + '/app')
JS
if test -s gallery/index.html; then cp -r gallery "$next/gallery"; fi
ln -s "$(basename "$next")" preview/next
if test -L preview/current; then
  ln -sfn "$(readlink preview/current)" preview/previous
fi
mv -Tf preview/next preview/current
