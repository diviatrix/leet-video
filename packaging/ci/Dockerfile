FROM archlinux:base-devel
ENV APPIMAGE_EXTRACT_AND_RUN=1 \
    HOME=/home/builder \
    PATH=/home/builder/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN pacman -Syu --noconfirm --needed \
      nodejs npm git curl zstd cmake ninja \
      webkit2gtk-4.1 gtk3 libayatana-appindicator glib2 pkgconf openssl libpulse \
      gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav \
      clang lld github-cli fuse2 && \
    pacman -Scc --noconfirm
RUN mkdir -p /tmp/nsis && cd /tmp/nsis && \
    curl -sLO https://deb.debian.org/debian/pool/main/n/nsis/nsis_3.13-1_amd64.deb && \
    curl -sLO https://deb.debian.org/debian/pool/main/n/nsis/nsis-common_3.13-1_all.deb && \
    for deb in *.deb; do \
      dir=${deb%.deb}; mkdir -p "$dir"; \
      bsdtar -xf "$deb" -C "$dir" && bsdtar -xf "$dir"/data.tar.* -C /; \
    done && \
    rm -rf /tmp/nsis
RUN useradd -m -u 1001 builder
COPY entrypoint.sh /usr/local/bin/ci-entrypoint.sh
RUN chmod +x /usr/local/bin/ci-entrypoint.sh
USER builder
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
      sh -s -- -y --profile minimal --default-toolchain stable && \
    rustup component add rustfmt && \
    rustup target add x86_64-pc-windows-msvc && \
    cargo install cargo-xwin --locked
USER root
WORKDIR /workspace
ENTRYPOINT ["/usr/local/bin/ci-entrypoint.sh"]
