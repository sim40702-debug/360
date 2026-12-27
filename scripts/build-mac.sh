#!/usr/bin/env bash
# Compila Sphere Studio sul Mac e crea i .dmg in release/.
# Uso:  npm run build:mac            (Apple Silicon + Intel)
#       npm run build:mac -- arm     (solo Apple Silicon)
#       npm run build:mac -- intel   (solo Intel)
set -euo pipefail
cd "$(dirname "$0")/.."

case "${1:-all}" in
  arm)   TARGETS=(aarch64-apple-darwin) ;;
  intel) TARGETS=(x86_64-apple-darwin) ;;
  *)     TARGETS=(aarch64-apple-darwin x86_64-apple-darwin) ;;
esac

need() { command -v "$1" >/dev/null || { echo "✗ Manca $1. $2"; exit 1; }; }
need node  "Installa Node.js 20+ da https://nodejs.org"
need cargo "Installa Rust da https://rustup.rs"
xcode-select -p >/dev/null 2>&1 || { echo "✗ Mancano gli strumenti di Xcode: esegui  xcode-select --install"; exit 1; }

# chiave di firma degli aggiornamenti (necessaria per creare i pacchetti di aggiornamento)
KEY="$HOME/.tauri/dji-sphere-studio.key"
if [ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  if [ -f "$KEY" ]; then
    export TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY")"
    export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
  else
    echo "✗ Chiave di firma degli aggiornamenti non trovata in $KEY"
    echo "  Creane una con:  npx tauri signer generate -w $KEY"
    echo "  e copia la chiave pubblica (.pub) in plugins.updater.pubkey di src-tauri/tauri.conf.json"
    exit 1
  fi
fi

[ -d node_modules ] || npm ci
for T in "${TARGETS[@]}"; do rustup target add "$T" >/dev/null; done
for T in "${TARGETS[@]}"; do
  case "$T" in aarch64*) node scripts/fetch-ffmpeg.mjs darwin-arm64 ;; *) node scripts/fetch-ffmpeg.mjs darwin-x64 ;; esac
done

for T in "${TARGETS[@]}"; do
  echo "▶ Compilazione ${T}…"
  npx tauri build --target "$T" --bundles app
done
bash scripts/make-dmg.sh
echo "✓ Fatto. Apri la cartella release/ e fai doppio clic sul .dmg."
