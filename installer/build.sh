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
cd installer
makensis -V2 -DVERSION="$VERSION" -DSRCEXE="../dist/fire-maker.exe" -DOUTDIR="../dist" fire-maker.nsi
echo "Made dist/fire-maker.exe and dist/FireMakerSetup-$VERSION.exe"
