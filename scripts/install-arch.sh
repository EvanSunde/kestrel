#!/usr/bin/env bash
# Build Kestrel from this checkout and install it for the current user (~/.local).
# Usage: ./scripts/install-arch.sh            install / update
#        ./scripts/install-arch.sh --uninstall
set -euo pipefail
cd "$(dirname "$0")/.."

PREFIX="${PREFIX:-$HOME/.local}"
BIN="$PREFIX/bin/kestrel-launcher"

if [[ "${1:-}" == "--uninstall" ]]; then
  rm -f "$BIN" "$PREFIX/share/applications/kestrel-launcher.desktop" "$PREFIX/share/icons/hicolor/256x256/apps/kestrel-launcher.png"
  echo "Removed Kestrel. Your library, prefixes and backups in ~/.local/share/kestrel were kept."
  exit 0
fi

need=(webkit2gtk-4.1 gtk3 librsvg base-devel nodejs npm rust)
missing=()
for p in "${need[@]}"; do pacman -Qq "$p" &>/dev/null || pacman -Qg "$p" &>/dev/null || missing+=("$p"); done
# rustup users already have cargo; don't force the rust package on them.
if [[ " ${missing[*]} " == *" rust "* ]] && command -v cargo >/dev/null; then missing=("${missing[@]/rust}"); fi
missing=($(printf '%s\n' "${missing[@]}" | sed '/^$/d'))
if ((${#missing[@]})); then
  echo "Installing build dependencies: ${missing[*]}"
  sudo pacman -S --needed --noconfirm "${missing[@]}"
fi

echo "Recommended runtime tools (optional):"
for t in umu-launcher gamemode lib32-gamemode mangohud lib32-mangohud gamescope winetricks lib32-vulkan-icd-loader; do
  pacman -Qq "$t" &>/dev/null && printf '  ✓ %s\n' "$t" || printf '  · %s  (sudo pacman -S %s)\n' "$t" "$t"
done

npm ci --no-audit --no-fund
npx tauri build --no-bundle

install -Dm755 src-tauri/target/release/kestrel "$BIN"
install -Dm644 packaging/kestrel.desktop "$PREFIX/share/applications/kestrel-launcher.desktop"
install -Dm644 src-tauri/icons/icon.png "$PREFIX/share/icons/hicolor/256x256/apps/kestrel-launcher.png"
sed -i "s|^Exec=kestrel-launcher|Exec=$BIN|" "$PREFIX/share/applications/kestrel-launcher.desktop"
update-desktop-database "$PREFIX/share/applications" 2>/dev/null || true
gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" 2>/dev/null || true

echo
echo "Installed: $BIN"
case ":$PATH:" in *":$PREFIX/bin:"*) ;; *) echo "Note: $PREFIX/bin is not on your PATH; launch Kestrel from your app menu.";; esac
