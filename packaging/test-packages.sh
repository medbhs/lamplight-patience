#!/bin/sh
# Installs, starts and removes the packages in dist/ on clean Ubuntu systems. Needs Docker.
#   packaging/test-packages.sh [UBUNTU_VERSION...]
set -eu
cd "$(dirname "$0")/.."
[ $# -gt 0 ] || set -- 22.04 24.04 26.04
if [ -z "${INSIDE:-}" ]; then
    logs=$(mktemp -d)
    trap 'rm -rf "$logs"' EXIT
    for v in "$@"; do
        (docker run --rm --init -e INSIDE=1 -v "$PWD:/src:ro" -w /src "ubuntu:$v" packaging/test-packages.sh "$v" \
            > "$logs/$v" 2>&1 && echo ok > "$logs/$v.ok") &
    done
    wait
    status=0
    for v in "$@"; do
        if [ -f "$logs/$v.ok" ]; then
            grep '^PASS' "$logs/$v"
        else
            status=1
            echo "FAIL Ubuntu $v"
            tail -n 30 "$logs/$v"
        fi
    done
    exit $status
fi

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends xvfb xauth x11-utils desktop-file-utils > /dev/null

# Start a command on an empty virtual screen and wait for its window, with the right identity.
opens() {
    # shellcheck disable=SC2016 # the inner shell expands these
    xvfb-run -a -s "-screen 0 1280x800x24" sh -c '
        "$@" & pid=$!
        for i in $(seq 60); do
            found=$(xwininfo -root -tree | grep "Lamplight Patience" | grep -c "\"lamplight-patience\"") || true
            [ "$found" -gt 0 ] && break; sleep 0.25
        done
        sleep 1; kill -0 $pid && kill $pid && [ "$found" -gt 0 ]' _ "$@"
}

apt-get install -y -qq --no-install-recommends ./dist/*.deb > /dev/null
lamplight-patience --version
desktop-file-validate /usr/share/applications/lamplight-patience.desktop
opens lamplight-patience --klondike
opens lamplight-patience --spider
apt-get purge -y -qq lamplight-patience > /dev/null
[ -z "$(find /usr -name '*lamplight*' -print)" ]
echo "PASS Ubuntu $1: Debian package installs, opens both games and removes cleanly"

# The libraries stay, as they would on any desktop. There is no FUSE in a container.
cp dist/*.AppImage /tmp/app.AppImage
APPIMAGE_EXTRACT_AND_RUN=1 /tmp/app.AppImage --version
export APPIMAGE_EXTRACT_AND_RUN=1
opens /tmp/app.AppImage --spider
echo "PASS Ubuntu $1: AppImage opens"
