#!/usr/bin/env bash
# Compila per macOS un ffmpeg minimo, ridistribuibile con licenza LGPL 2.1 o successiva:
# niente parti GPL o "nonfree"; H.264/H.265 sono codificati da macOS (VideoToolbox).
# Uso: bash scripts/build-ffmpeg-mac.sh <arm64|x86_64> <file di destinazione>
#      FFMPEG_SRC=/percorso/ffmpeg-<versione>.tar.xz  per usare un sorgente già scaricato
set -euo pipefail
VERSION=8.1.4
SHA256=8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac
ARCH=$1; OUT=$2
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT
SRC=${FFMPEG_SRC:-$WORK/ffmpeg.tar.xz}
[ -f "$SRC" ] || curl -fsSL "https://ffmpeg.org/releases/ffmpeg-$VERSION.tar.xz" -o "$SRC"
echo "$SHA256  $SRC" | shasum -a 256 -c - >/dev/null || { echo "✗ Il sorgente di ffmpeg non corrisponde a quello atteso"; exit 1; }
tar -xf "$SRC" -C "$WORK"
cd "$WORK/ffmpeg-$VERSION"

FLAGS="-arch $ARCH -mmacosx-version-min=11.0"
EXTRA=()
[ "$ARCH" = "$(uname -m)" ] || EXTRA+=(--enable-cross-compile)
[ "$ARCH" = arm64 ] || command -v nasm >/dev/null || EXTRA+=(--disable-x86asm)
./configure --arch="$ARCH" --target-os=darwin --cc=clang ${EXTRA[@]+"${EXTRA[@]}"} \
  --extra-cflags="$FLAGS" --extra-ldflags="$FLAGS" \
  --disable-everything --disable-autodetect --disable-network --disable-doc --disable-debug \
  --disable-ffplay --disable-ffprobe --disable-avdevice \
  --enable-videotoolbox --enable-encoder=h264_videotoolbox,hevc_videotoolbox \
  --enable-decoder=mjpeg,h264,hevc --enable-parser=mjpeg,h264,hevc \
  --enable-demuxer=image2,mov --enable-muxer=mp4,null --enable-protocol=file,pipe \
  --enable-bsf=h264_metadata,hevc_metadata,extract_extradata \
  --enable-filter=scale,setsar,scroll,fps,format,xfade,concat,null,settb,trim >/dev/null
make -j"$(sysctl -n hw.ncpu)" ffmpeg >/dev/null 2>"$WORK/make.log" || { tail -30 "$WORK/make.log"; exit 1; }
strip ffmpeg
codesign --force --sign - ffmpeg
cp ffmpeg "$OUT"
echo "✓ ffmpeg $VERSION ($ARCH, LGPL) → $OUT"
