#!/bin/sh
# Builds dist/lamplight-patience_VERSION_ARCH.deb.
set -eu
cd "$(dirname "$0")/.."
id=lamplight-patience
version=$(packaging/version.sh)
arch=$(dpkg --print-architecture)
target=${CARGO_TARGET_DIR:-target}
cargo build --release --locked --bin $id
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 755 "$root"
packaging/stage.sh "$target/release/$id" "$root/usr"

doc=$root/usr/share/doc/$id
date=$(sed -n "s/^## \[$version\] - //p" CHANGELOG.md)
{
    echo "$id ($version) stable; urgency=medium"
    echo
    echo "  * New release; CHANGELOG.md.gz lists the changes."
    echo
    echo " -- The Lamplight Patience contributors <medbhs@users.noreply.github.com>  $(date -R -u -d "${date:-now}")"
} | gzip -9n > "$doc/changelog.gz"

# The program loads its window-system libraries at run time, so tools cannot detect them.
libc=$(objdump -T "$target/release/$id" | grep -o 'GLIBC_2\.[0-9]*' | sort -Vu | tail -n 1 | cut -d_ -f2)
mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: $id
Version: $version
Architecture: $arch
Maintainer: The Lamplight Patience contributors <medbhs@users.noreply.github.com>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Section: games
Priority: optional
Depends: libc6 (>= $libc), libgcc-s1, libfontconfig1, libegl1, libwayland-client0, libwayland-cursor0, libwayland-egl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxrandr2
Recommends: pipewire-bin | pulseaudio-utils | alsa-utils
Description: Klondike and Spider patience for the desktop
 Two complete card games with original artwork, hints, undo, automatic
 moves, numbered deals and statistics. Spider can be played with one, two
 or four suits, and Klondike by drawing one or three cards.
EOF
(cd "$root" && find usr -type f -exec md5sum {} + > DEBIAN/md5sums)
mkdir -p dist
dpkg-deb --root-owner-group -Zxz --build "$root" "dist/${id}_${version}_${arch}.deb"
