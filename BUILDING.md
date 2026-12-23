# Building

## What you need

- Rust 1.92 or newer. Releases use 1.93.1.
- A C linker, `pkg-config` and the Fontconfig headers. On Debian and Ubuntu:

        sudo apt install gcc pkg-config libfontconfig-dev

Slint, the interface toolkit, is an ordinary Cargo dependency and needs no separate installation.

## Build and run

    cargo run --release
    cargo test

To try the interface tests, which play both games to a win with real pointer and key events:

    cargo build --examples
    SLINT_BACKEND=winit-software xvfb-run -a target/debug/examples/drive /tmp/shots klondike
    SLINT_BACKEND=winit-software xvfb-run -a target/debug/examples/drive /tmp/shots spider

If GNOME calls your development build "Unknown", run `packaging/install.sh` once: the desktop takes
the name and icon from the installed launcher.

## Packages

Release packages are built in a container based on Ubuntu 22.04, so they also run on older systems.
You need only Docker; the image pins the compiler and tools.

    packaging/docker.sh packaging/build-deb.sh         # dist/*.deb
    packaging/docker.sh packaging/build-appimage.sh    # dist/*.AppImage
    packaging/test-packages.sh                         # tries both on clean Ubuntu systems

`build-deb.sh` also works without Docker, but then needs a system at least as new as yours to run.

The Flatpak is built from source without network access. With `flatpak-builder`
(and, on Ubuntu, `librsvg2-common`) installed:

    python3 packaging/flatpak/cargo-sources.py
    flatpak-builder --user --install --force-clean --install-deps-from=flathub target/flatpak \
        packaging/flatpak/io.github.medbhs.LamplightPatience.yml

## Releasing

1. Set the version in `Cargo.toml`, then run `cargo check` to update `Cargo.lock`.
2. Date the section in `CHANGELOG.md` and add a `<release>` to `packaging/lamplight-patience.metainfo.xml`.
3. Commit, then push a tag such as `v0.9.0`.

GitHub Actions checks that the versions agree, tests and packages the tag, and prepares a **draft**
release. Nothing is public until a maintainer presses *Publish*.
