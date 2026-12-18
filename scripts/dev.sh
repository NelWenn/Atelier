#!/bin/sh
# Builds Atelier for Windows from macOS and runs it in a Parallels VM: scripts/dev.sh help
set -eu
cd "$(dirname "$0")/.."
VM="${ATELIER_VM:-Windows 11}"
SHARE="${ATELIER_SHARE:-atelier-dist}"
# Registry crates' panic locations hold absolute paths: keep the home folder out of builds.
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="--remap-path-prefix=$HOME=~"
export CARGO_TARGET_AARCH64_PC_WINDOWS_MSVC_RUSTFLAGS="--remap-path-prefix=$HOME=~"
DIR='%LOCALAPPDATA%\Atelier'
# WM_CLOSE first (the bar restores the native taskbar on its way out), then force; atelier.exe is an installed copy.
EXES="/im atelier.exe /im atelier-arm64.exe /im atelier-x64.exe"
STOP="taskkill $EXES >nul 2>&1 & ping -n 3 127.0.0.1 >nul & taskkill /f $EXES >nul 2>&1 & ping -n 2 127.0.0.1 >nul"

usage() {
  cat <<'EOF'
Usage: scripts/dev.sh <command> [arm64|x64]
  run [arch]        build that arch (default arm64) and start the taskbar in the VM
  settings [arch]   same, and open the settings window
  ui [arch]         build and open its settings window alone (atelier-ui.exe), with its own
                    config (%TEMP%\atelier-ui.ini); the running bar is left untouched
  test [arch]       build the unit tests for that arch and run them in the VM
  stop              close the taskbar and bring the native one back
  build             build both: dist/atelier-arm64.exe and dist/atelier-x64.exe
  pack              build both, then the installer (one file, either arch) as ~/Documents/Atelier.exe
  release           build both, then dist/Atelier-Setup-<version>.exe; prints its path and SHA-256
Environment: ATELIER_VM (default "Windows 11"), ATELIER_SHARE (VM share of dist/, default atelier-dist)
EOF
}

target_of() {
  case "$1" in
    x64) target=x86_64-pc-windows-msvc ;;
    arm64) target=aarch64-pc-windows-msvc ;;
    *) echo "unknown arch '$1' (x64 | arm64)" >&2; exit 1 ;;
  esac
}

version_of() {
  sed -n 's/^version = "\(.*\)"/\1/p' "$1" | head -1
}

# The installer embeds both builds, so it comes after them; x64 runs everywhere (emulated on ARM64).
setup() {
  build arm64
  build x64
  (cd installer && cargo xwin build --release --target x86_64-pc-windows-msvc)
  setup=installer/target/x86_64-pc-windows-msvc/release/Atelier-Setup.exe
}

build() {
  target_of "$1"
  cargo xwin build --release --target "$target"
  mkdir -p dist
  cp "target/$target/release/atelier.exe" "dist/atelier-$1.exe"
}

vm() {
  prlctl exec "$VM" --current-user cmd /c "$1"
}

share() {
  # Re-points the share if the project folder moved.
  if ! prlctl list -i "$VM" | grep -qF "$SHARE (+) path='$PWD/dist'"; then
    prlctl set "$VM" --shf-host-del "$SHARE" >/dev/null 2>&1 || true
    prlctl set "$VM" --shf-host on --shf-host-add "$SHARE" --path "$PWD/dist" --mode ro >/dev/null
  fi
}

deploy() {
  share
  # Copied locally first: run from a network path, Windows asks about an unknown publisher.
  vm "$STOP & mkdir $DIR 2>nul & copy /y \\\\Mac\\$SHARE\\atelier-$1.exe $DIR\\ >nul || exit 1 & exit 0"
}

case "${1:-run}" in
  build)
    build arm64
    build x64
    ;;
  pack)
    setup
    cp "$setup" "$HOME/Documents/Atelier.exe"
    echo "$HOME/Documents/Atelier.exe"
    ;;
  release)
    version=$(version_of Cargo.toml)
    [ "$version" = "$(version_of installer/Cargo.toml)" ] || { echo "Cargo.toml and installer/Cargo.toml versions differ" >&2; exit 1; }
    setup
    out="dist/Atelier-Setup-$version.exe"
    cp "$setup" "$out"
    if LC_ALL=C grep -qaF "$HOME" "$out"; then echo "$out still embeds $HOME" >&2; exit 1; fi
    echo "$PWD/$out"
    shasum -a 256 "$out" | cut -d ' ' -f 1
    ;;
  run)
    arch="${2:-arm64}"
    build "$arch"
    deploy "$arch"
    # Through explorer.exe: with start, prlctl exec would wait for the app to exit.
    vm "explorer.exe $DIR\\atelier-$arch.exe & exit 0"
    echo "Taskbar started in '$VM' (atelier-$arch.exe)"
    ;;
  settings)
    arch="${2:-arm64}"
    build "$arch"
    deploy "$arch"
    vm "explorer.exe $DIR\\atelier-$arch.exe & exit 0"
    prlctl exec "$VM" --current-user powershell -NoProfile -Command "Start-Process -FilePath \"\$env:LOCALAPPDATA\\Atelier\\atelier-$arch.exe\" -ArgumentList '--settings'"
    echo "Settings opened in '$VM'"
    ;;
  ui)
    arch="${2:-arm64}"
    build "$arch"
    share
    vm "taskkill /f /im atelier-ui.exe >nul 2>&1 & ping -n 2 127.0.0.1 >nul & mkdir $DIR 2>nul & copy /y \\\\Mac\\$SHARE\\atelier-$arch.exe $DIR\\atelier-ui.exe >nul || exit 1 & exit 0"
    # Single quotes: prlctl drops inner double quotes.
    prlctl exec "$VM" --current-user powershell -NoProfile -Command '$env:ATELIER_CONFIG = Join-Path $env:TEMP atelier-ui.ini; Start-Process -FilePath (Join-Path $env:LOCALAPPDATA Atelier\atelier-ui.exe) -ArgumentList --settings'
    echo "Settings window of this build opened in '$VM' (atelier-ui.exe)"
    ;;
  test)
    arch="${2:-arm64}"
    target_of "$arch"
    exe=$(cargo xwin test --release --no-run --target "$target" 2>&1 | tee /dev/stderr | sed -n 's/.*(\(target\/[^)]*\.exe\))$/\1/p' | tail -1)
    [ -n "$exe" ] || { echo "no test executable" >&2; exit 1; }
    mkdir -p dist
    cp "$exe" "dist/atelier-tests-$arch.exe"
    share
    vm "\\\\Mac\\$SHARE\\atelier-tests-$arch.exe"
    ;;
  stop)
    vm "$STOP & (if exist $DIR\\atelier-arm64.exe ($DIR\\atelier-arm64.exe --restore) else ($DIR\\atelier-x64.exe --restore)) & exit 0"
    echo "Taskbar stopped, native taskbar restored"
    ;;
  help | -h | --help)
    usage
    ;;
  *)
    usage >&2
    exit 1
    ;;
esac
