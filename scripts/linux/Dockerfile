# syntax=docker/dockerfile:1
# Images for scripts/dist-linux.sh.
# pack:  x64 Ubuntu 22.04, the oldest system the Linux files support. Makes the .deb and the AppImage.
# build: compiles for x64 on the machine's own processor, against the libraries of `pack`.
#        Compiling inside an emulated x64 image takes far longer, and Node crashes there.
FROM --platform=linux/amd64 rust:1.99.1-slim-bookworm AS rust-x64

FROM --platform=linux/amd64 ubuntu:22.04 AS pack
ENV DEBIAN_FRONTEND=noninteractive RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential ca-certificates curl desktop-file-utils file libayatana-appindicator3-dev \
      librsvg2-dev libssl-dev libwebkit2gtk-4.1-dev libxdo-dev patchelf pkg-config python3-minimal \
      squashfs-tools wget xdg-utils zsync \
    && rm -rf /var/lib/apt/lists/*
COPY --from=rust-x64 /usr/local/rustup /usr/local/rustup
COPY --from=rust-x64 /usr/local/cargo /usr/local/cargo
# Tauri's packer, from its own releases.
RUN curl -fsSL -o /tmp/tauri.tgz https://github.com/tauri-apps/tauri/releases/download/tauri-cli-v2.13.0/cargo-tauri-x86_64-unknown-linux-gnu.tgz \
    && echo "b1c20ce3911604d27a61b7c7db67bf621e316c6e9d75f52c4b77d78c7069d42a  /tmp/tauri.tgz" | sha256sum -c - \
    && tar -xzf /tmp/tauri.tgz -C /usr/local/bin cargo-tauri && rm /tmp/tauri.tgz

FROM rust:1.99.1-slim-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends \
      git gcc g++ gcc-x86-64-linux-gnu g++-x86-64-linux-gnu pkg-config \
    && rm -rf /var/lib/apt/lists/* && rustup target add x86_64-unknown-linux-gnu
COPY --from=pack /usr/lib/x86_64-linux-gnu /sysroot/usr/lib/x86_64-linux-gnu
COPY --from=pack /usr/lib/gcc /sysroot/usr/lib/gcc
COPY --from=pack /usr/lib64 /sysroot/usr/lib64
COPY --from=pack /usr/include /sysroot/usr/include
COPY --from=pack /usr/share/pkgconfig /sysroot/usr/share/pkgconfig
# Links that point at / would leave the copied system and find this image's own libraries.
RUN ln -s usr/lib /sysroot/lib && ln -s usr/lib64 /sysroot/lib64 \
    && ln -sfn ../lib/x86_64-linux-gnu/ld-linux-x86-64.so.2 /sysroot/usr/lib64/ld-linux-x86-64.so.2 \
    && find /sysroot/usr/lib/x86_64-linux-gnu -maxdepth 1 -type l -lname "/*" \
       | while read -r l; do ln -sfn "/sysroot$(readlink "$l")" "$l"; done
ENV PKG_CONFIG_ALLOW_CROSS=1 \
    PKG_CONFIG_SYSROOT_DIR=/sysroot \
    PKG_CONFIG_LIBDIR=/sysroot/usr/lib/x86_64-linux-gnu/pkgconfig:/sysroot/usr/share/pkgconfig \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=--sysroot=/sysroot -C link-arg=-Wl,-rpath-link,/sysroot/usr/lib/x86_64-linux-gnu" \
    CFLAGS_x86_64_unknown_linux_gnu="--sysroot=/sysroot" \
    CARGO_TARGET_DIR=/target
# The tests check what a normal user cannot read, which root always can.
RUN useradd -m tester && mkdir -p /src /target && chown tester /src /target /usr/local/cargo
USER tester
WORKDIR /src
