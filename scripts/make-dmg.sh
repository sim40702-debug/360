#!/usr/bin/env bash
# Crea i .dmg dai bundle .app già compilati, senza richiedere l'automazione del Finder.
# Uso: npm run dist:dmg   (dopo `npx tauri build --target <triple> --bundles app`)
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(node -p "require('./src-tauri/tauri.conf.json').version")
mkdir -p release
for T in aarch64-apple-darwin x86_64-apple-darwin; do
  APP="src-tauri/target/$T/release/bundle/macos/Sphere Studio.app"
  [ -d "$APP" ] || { echo "• $T: bundle assente, salto"; continue; }
  ARCH=$([ "$T" = aarch64-apple-darwin ] && echo aarch64 || echo x64)
  OUT="release/Sphere Studio_${VERSION}_${ARCH}.dmg"
  STAGE=$(mktemp -d); chmod 755 "$STAGE"
  cp -R "$APP" "$STAGE/"
  # firma ad-hoc solo se il bundle non ha già una firma valida
  if ! codesign --verify --deep --strict "$STAGE/Sphere Studio.app" 2>/dev/null; then
    codesign --force --deep --options runtime --sign - "$STAGE/Sphere Studio.app"
  fi
  # senza Developer ID macOS blocca il primo avvio: istruzioni accanto all'app
  # (BOM iniziale: TextEdit riconosce così gli accenti UTF-8)
  SIGN_INFO=$(codesign -dvv "$STAGE/Sphere Studio.app" 2>&1)
  if [[ "$SIGN_INFO" != *"Authority=Developer ID"* ]]; then
    { printf '\xef\xbb\xbf'; cat scripts/dmg-leggimi.txt; } > "$STAGE/LEGGIMI - Come aprire l'app.txt"
  fi
  ln -s /Applications "$STAGE/Applications"
  rm -f "$OUT"
  hdiutil create -volname "Sphere Studio" -srcfolder "$STAGE" -ov -format UDZO "$OUT" >/dev/null
  rm -rf "$STAGE"
  echo "✓ $OUT ($(du -h "$OUT" | cut -f1))"
done
