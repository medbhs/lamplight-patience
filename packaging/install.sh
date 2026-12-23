#!/bin/sh
# Installs for the current user under ~/.local (or $PREFIX).
#   install.sh             program, launcher and icons
#   install.sh --desktop   the same, plus a launcher on the desktop
#   install.sh --remove    uninstall
set -eu
id=lamplight-patience
here=$(cd "$(dirname "$0")" && pwd)
prefix=${PREFIX:-$HOME/.local}
bin=$prefix/bin/$id
apps=$prefix/share/applications
theme=$prefix/share/icons/hicolor
desktop=$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")

refresh() {
    # GNOME notices new icons by the folder's date. A cache is refreshed only if one exists:
    # creating one here could hide icons that other programs add later.
    touch "$theme"
    if [ -f "$theme/icon-theme.cache" ]; then gtk-update-icon-cache -qtf "$theme" || true; fi
    if command -v update-desktop-database >/dev/null; then update-desktop-database -q "$apps" || true; fi
}

case ${1:-} in
--remove)
    rm -f "$bin" "$apps/$id.desktop" "$desktop/$id.desktop" "$theme"/*/apps/$id.png "$theme/scalable/apps/$id.svg"
    if [ -d "$theme" ]; then refresh; fi
    echo "Removed. Settings and statistics remain in ~/.config/$id."
    exit 0
    ;;
"" | --desktop) ;;
*)
    echo "Usage: install.sh [--desktop | --remove]" >&2
    exit 2
    ;;
esac

install -Dm755 "$here/../target/release/$id" "$bin"
(cd "$here/icons/hicolor" && find . -type f) | while read -r icon; do
    install -Dm644 "$here/icons/hicolor/$icon" "$theme/$icon"
done
mkdir -p "$apps"
# An absolute path works even when ~/.local/bin is not on the desktop's PATH.
sed "s|^Exec=$id|Exec=\"$bin\"|" "$here/$id.desktop" > "$apps/$id.desktop"
refresh
if [ "${1:-}" = "--desktop" ]; then
    install -Dm755 "$apps/$id.desktop" "$desktop/$id.desktop"
    # Ubuntu asks for "Allow Launching" on desktop files that are not marked as trusted.
    gio set "$desktop/$id.desktop" metadata::trusted true 2>/dev/null || echo "Right-click the desktop icon and choose Allow Launching."
fi
echo "Installed $bin"
