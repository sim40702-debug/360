#!/usr/bin/env bash
# Crea i .dmg dai bundle .app già compilati, senza richiedere l'automazione del Finder.
# Uso: npm run dist:dmg   (dopo `npx tauri build --target <triple> --bundles app`)
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(node -p "require('./src-tauri/tauri.conf.json').version")
mkdir -p release
for T in aarch64-apple-darwin x86_64-apple-darwin; do
  APP="src-tauri/target/$T/release/bundle/macos/DJI Sphere Studio.app"
  [ -d "$APP" ] || { echo "• $T: bundle assente, salto"; continue; }
  ARCH=$([ "$T" = aarch64-apple-darwin ] && echo aarch64 || echo x64)
  OUT="release/DJI Sphere Studio_${VERSION}_${ARCH}.dmg"
  STAGE=$(mktemp -d)
  cp -R "$APP" "$STAGE/"
  # firma ad-hoc dell'intero bundle se non è già firmato con un Developer ID
  if ! codesign -dv "$STAGE/DJI Sphere Studio.app" 2>&1 | grep -q "Authority=Developer ID"; then
    codesign --force --deep --sign - "$STAGE/DJI Sphere Studio.app"
  fi
  ln -s /Applications "$STAGE/Applications"
  rm -f "$OUT"
  hdiutil create -volname "DJI Sphere Studio" -srcfolder "$STAGE" -ov -format UDZO "$OUT" >/dev/null
  rm -rf "$STAGE"
  echo "✓ $OUT ($(du -h "$OUT" | cut -f1))"
done
