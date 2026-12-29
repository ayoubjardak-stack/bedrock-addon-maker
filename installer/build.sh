#!/bin/sh
# Builds the Windows exe and the installer. Needs Rust with the
# x86_64-pc-windows-gnu target, mingw-w64 and NSIS (makensis).
set -e
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
TARGET_DIR=${CARGO_TARGET_DIR:-target}
cargo build --release --target x86_64-pc-windows-gnu
EXE="$TARGET_DIR/x86_64-pc-windows-gnu/release/fire-maker.exe"
mkdir -p dist
cp "$EXE" dist/fire-maker.exe
# The mingw build loads WebView2 through Microsoft's loader dll, which the webview2-com-sys
# crate ships. It has to sit beside the exe, so the installer carries it.
EXTRA=""
WV=$(sed -n '/^name = "webview2-com-sys"/{n;s/^version = "\(.*\)"/\1/p}' Cargo.lock | head -1)
DLL=$(ls "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/webview2-com-sys-"$WV"/x64/WebView2Loader.dll 2>/dev/null | head -1)
if [ -n "$DLL" ]; then
  cp "$DLL" dist/WebView2Loader.dll
  EXTRA="-DWEBVIEW2DLL=../dist/WebView2Loader.dll"
else
  echo "Warning: WebView2Loader.dll not found; the Blockbench panel won't start in this build." >&2
fi
cd installer
makensis -V2 -DVERSION="$VERSION" -DSRCEXE="../dist/fire-maker.exe" -DOUTDIR="../dist" $EXTRA fire-maker.nsi
echo "Made dist/fire-maker.exe and dist/FireMakerSetup-$VERSION.exe"
