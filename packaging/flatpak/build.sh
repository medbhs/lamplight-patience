#!/bin/sh
# Builds dist/Lamplight_Patience-VERSION-x86_64.flatpak. Needs flatpak and flatpak-builder.
set -eu
cd "$(dirname "$0")/../.."
id=io.github.medbhs.LamplightPatience
work=${FLATPAK_WORK:-target/flatpak}
python3 packaging/flatpak/cargo-sources.py
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak-builder --user --force-clean --disable-rofiles-fuse --install-deps-from=flathub \
    --state-dir="$work/state" --repo="$work/repo" "$work/build" "packaging/flatpak/$id.yml"
mkdir -p dist
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$work/repo" "dist/Lamplight_Patience-$(packaging/version.sh)-x86_64.flatpak" "$id"
