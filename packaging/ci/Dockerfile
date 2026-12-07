# Сборочное окружение Stream Tracker: ОДИН образ для всех платформ —
# Linux (AppImage+deb), Arch (pacman/makepkg), Windows (NSIS, кросс-сборка).
#
# База — Arch Linux: makepkg родной, а GStreamer-плагины бандла качаются из
# репозиториев Arch (scripts/fetch-gstreamer-plugins.sh) — с ними совпадают и
# soname, и glibc, поэтому linuxdeploy укомплектовывает AppImage целиком.
# NSIS в репозиториях Arch нет — makensis берётся из Debian-пакета.
#
# Воркфлоу .github/workflows/release.yml поднимает на раннере ОДИН контейнер
# (нужен только Docker) и работает в нём через docker exec:
#   docker build -t stream-tracker-builder -f packaging/ci/Dockerfile packaging/ci
#   docker start stream-tracker-builder   # создать: docker create ... sleep infinity
# Контейнер переиспользуется и только выключается (docker stop) — кэши
# cargo/npm сохраняются между запусками, повторная сборка быстрая.
FROM archlinux:base-devel

# linuxdeploy (сборка AppImage) сам является AppImage: без FUSE в контейнере
# он запускается в режиме self-extract.
ENV APPIMAGE_EXTRACT_AND_RUN=1 \
    HOME=/home/builder \
    PATH=/home/builder/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

# Зависимости:
# - компиляция tauri (webkit2gtk/gtk/appindicator), openssl, pkgconf;
# - gstreamer со всеми зависимостями плагинов бандла (zxing, x265, vpx, …);
# - node (фронтенд), rustup (сборка + std для кросс-таргета Windows), git
#   (версия пакета), zstd (архивы);
# - github-cli (публикация релиза), fuse2 (AppImage); запуск без root —
#   setpriv из util-linux (gosu в Arch есть только в AUR).
RUN pacman -Syu --noconfirm --needed \
      nodejs npm git curl zstd \
      webkit2gtk-4.1 gtk3 libayatana-appindicator glib2 pkgconf openssl \
      gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav \
      clang lld github-cli fuse2 && \
    pacman -Scc --noconfirm

# NSIS (makensis + стабы/инклюды) — в Arch его нет, берём Debian-пакеты.
# Версия зафиксирована: URL пул Debian стабилен для конкретной версии.
RUN mkdir -p /tmp/nsis && cd /tmp/nsis && \
    curl -sLO https://deb.debian.org/debian/pool/main/n/nsis/nsis_3.13-1_amd64.deb && \
    curl -sLO https://deb.debian.org/debian/pool/main/n/nsis/nsis-common_3.13-1_all.deb && \
    for deb in *.deb; do \
      dir=${deb%.deb}; mkdir -p "$dir"; \
      bsdtar -xf "$deb" -C "$dir" && bsdtar -xf "$dir"/data.tar.* -C /; \
    done && \
    rm -rf /tmp/nsis

# makepkg работает только от обычного пользователя — команды внутри контейнера
# выполняются от builder с uid/gid владельца /workspace (см. entrypoint,
# запуск через setpriv: gosu в Arch есть только в AUR).
RUN useradd -m -u 1001 builder
COPY entrypoint.sh /usr/local/bin/ci-entrypoint.sh
RUN chmod +x /usr/local/bin/ci-entrypoint.sh

# Rust (rustup) + std для кросс-сборки Windows + cargo-xwin: у системного rust
# нет компонента для x86_64-pc-windows-msvc, нужен rustup.
USER builder
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
      sh -s -- -y --profile minimal --default-toolchain stable && \
    rustup target add x86_64-pc-windows-msvc && \
    cargo install cargo-xwin --locked

USER root
WORKDIR /workspace
ENTRYPOINT ["/usr/local/bin/ci-entrypoint.sh"]
