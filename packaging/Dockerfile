# Everything needed to check, build and package a release. Used by packaging/docker.sh and CI.
# Ubuntu 22.04 is deliberate: programs built against its older glibc also run on newer systems.
FROM ubuntu:22.04@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f

RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        appstream binutils ca-certificates curl desktop-file-utils file fontconfig fonts-dejavu-core gcc \
        git libc6-dev libegl1 libfontconfig-dev libxkbcommon-x11-0 libxcursor1 libxi6 libxrandr2 \
        lintian pkg-config python3 shellcheck squashfs-tools xauth xvfb zstd \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/opt/rustup PATH=/opt/cargo/bin:$PATH
RUN set -eu; cd /tmp; \
    fetch() { curl -fsSL -o "$2" "$1"; echo "$3  $2" | sha256sum -c -; }; \
    fetch https://static.rust-lang.org/rustup/archive/1.29.4/x86_64-unknown-linux-gnu/rustup-init rustup-init \
        dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13; \
    chmod +x rustup-init; \
    CARGO_HOME=/opt/cargo ./rustup-init -y --no-modify-path --profile minimal --default-toolchain 1.93.1 -c rustfmt -c clippy; \
    fetch https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz deny.tgz \
        f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c; \
    tar -xzf deny.tgz --strip-components=1 -C /opt/cargo/bin --wildcards '*/cargo-deny'; \
    fetch https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz actionlint.tgz \
        8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8; \
    tar -xzf actionlint.tgz -C /opt/cargo/bin actionlint; \
    mkdir -p /opt/appimage; \
    fetch https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 /opt/appimage/runtime-x86_64 \
        2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d; \
    chmod -R a+rX /opt; rm -f rustup-init deny.tgz actionlint.tgz
WORKDIR /work
