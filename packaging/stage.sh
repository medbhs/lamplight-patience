#!/bin/sh
# Lays out an installation: stage.sh BINARY PREFIX. Shared by every package format.
set -eu
cd "$(dirname "$0")/.."
id=lamplight-patience
binary=$1
prefix=$2
install -Dm755 "$binary" "$prefix/bin/$id"
install -Dm644 "packaging/$id.desktop" "$prefix/share/applications/$id.desktop"
install -Dm644 "packaging/$id.metainfo.xml" "$prefix/share/metainfo/io.github.medbhs.LamplightPatience.metainfo.xml"
(cd packaging/icons/hicolor && find . -type f) | while read -r icon; do
    install -Dm644 "packaging/icons/hicolor/$icon" "$prefix/share/icons/hicolor/$icon"
done
doc=$prefix/share/doc/$id
install -d "$doc" "$prefix/share/man/man6"
install -m644 LICENSE "$doc/copyright"
gzip -9nc THIRD_PARTY_LICENSES.md > "$doc/THIRD_PARTY_LICENSES.md.gz"
gzip -9nc CHANGELOG.md > "$doc/CHANGELOG.md.gz"
gzip -9nc "packaging/$id.6" > "$prefix/share/man/man6/$id.6.gz"
chmod 644 "$doc"/* "$prefix/share/man/man6/$id.6.gz"
