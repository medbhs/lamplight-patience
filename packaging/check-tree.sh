#!/bin/sh
# Refuses files that must never be published. Reads the files git would publish.
set -eu
cd "$(dirname "$0")/.."
files=$(git ls-files --cached --others --exclude-standard)
bad=$(echo "$files" | grep -iE '\.(dll|exe|mui|wma|sht|cab|ico|pem|key|deb|appimage)$|(^|/)\.env' || true)
# Only the project's own icons and screenshots may be binary.
odd=$(echo "$files" | grep -iE '\.(png|jpe?g|gif|bmp|webp|wav|ogg|mp3|ttf|otf|zip|gz)$' |
    grep -vE '^(packaging/icons/hicolor/|docs/screenshots/|docs/social-preview\.png$)' || true)
secrets=$(echo "$files" | grep -v '^packaging/check-tree\.sh$' | tr '\n' '\0' |
    xargs -0 grep -lE 'BEGIN [A-Z ]*PRIVATE KEY|gh[pousr]_[A-Za-z0-9]{30}|AKIA[0-9A-Z]{16}|/home/[a-z]+/' || true)
if [ -n "$bad$odd$secrets" ]; then
    printf 'These files must not be published:\n%s\n' "$bad $odd $secrets" >&2
    exit 1
fi
echo "No forbidden files, secrets or personal paths."
