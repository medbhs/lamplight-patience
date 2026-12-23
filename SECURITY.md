# Security

## Supported versions

Fixes are made for the latest release only.

## Reporting a problem

Please report vulnerabilities privately with **Report a vulnerability** on the repository's
Security tab, not in a public issue. Say which version you use and how to reproduce the problem.
This is a volunteer project, so there is no guaranteed response time.

## What the program does

It makes no network connections and needs no special permissions. It writes only its settings,
statistics and generated sounds, under `~/.config/lamplight-patience` and
`~/.cache/lamplight-patience`. To play a sound it starts `pw-play`, `paplay` or `aplay` from your
`PATH`. The Slint logo in the About screen opens Slint's website when clicked.
