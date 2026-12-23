#!/bin/sh
# Builds dist/Lamplight_Patience-VERSION-x86_64.AppImage. Run it through packaging/docker.sh.
# An AppImage is a small starter program followed by a squashfs of the application folder.
set -eu
cd "$(dirname "$0")/.."
id=lamplight-patience
version=$(packaging/version.sh)
target=${CARGO_TARGET_DIR:-target}
runtime=${APPIMAGE_RUNTIME:-/opt/appimage/runtime-x86_64}
cargo build --release --locked --bin $id
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
chmod 755 "$dir"
packaging/stage.sh "$target/release/$id" "$dir/usr"
ln -s "usr/share/applications/$id.desktop" "$dir/$id.desktop"
ln -s "usr/share/icons/hicolor/256x256/apps/$id.png" "$dir/$id.png"
ln -s "$id.png" "$dir/.DirIcon"
ln -s "usr/bin/$id" "$dir/AppRun"
mkdir -p dist
out=dist/Lamplight_Patience-$version-x86_64.AppImage
mksquashfs "$dir" "$dir.sqfs" -root-owned -noappend -comp zstd -quiet -no-progress
cat "$runtime" "$dir.sqfs" > "$out"
rm -f "$dir.sqfs"
chmod +x "$out"
echo "Built $out"
