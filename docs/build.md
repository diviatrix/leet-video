# Building and running (for developers)

Instructions for building from sources. Users should take ready-made builds
(see README → "Usage").

## Structure

```
crates/st-core/     # data models, JSON schemas, atomic read/write
crates/st-obs/      # obs-websocket v5 client
crates/st-hotkeys/  # global hotkeys + input capture for APM
crates/st-export/   # clip rendering via ffmpeg (sidecar)
crates/st-audio/    # microphone capture: device list, per-second level peaks
src-tauri/          # Tauri app (tray + bridge for the UI)
src/                # frontend (React + TypeScript + Vite)
packaging/arch/     # PKGBUILD for Arch Linux (pacman package)
packaging/ci/       # Docker build environment (single image for all platforms)
docs/               # documentation
```

## Development

```bash
npm install

./scripts/fetch-gstreamer-plugins.sh

npm run tauri dev

cargo test --workspace
```

When building with cargo directly (without tauri-cli) the production mode is
required: `cargo build --release --package stream-tracker-app --features custom-protocol`.
Without the feature the WebView loads devUrl instead of embedded assets — a
white screen.

### C++ ABI (Linux)

All C++ in the build must use the old libstdc++ ABI
(`_GLIBCXX_USE_CXX11_ABI=0`). The prebuilt sherpa-onnx/onnxruntime archives are
old-ABI, while whisper.cpp is compiled from source; mixing regex/string COMDATs
from both ABIs in one binary corrupts the heap (crash in onnxruntime device
discovery). `.cargo/config.toml` sets `CXXFLAGS` when it is not already set; if
your environment defines `CXXFLAGS` (e.g. makepkg), append
`-D_GLIBCXX_USE_CXX11_ABI=0` yourself — the Arch PKGBUILD does this in
`build()`.

## Versioning

The single source of the app version is `Cargo.toml` → `[workspace.package]
version` (`x.y.z`): **x** — major, bumped manually by the owner only; **y** —
big features or feature packs (for example LLM video analysis, audio LLM
analysis with text-edited timeline crops); **z** — bumped before every push.
`tauri.conf.json` intentionally has no `version` field — Tauri reads the
version from `Cargo.toml`; the build scripts and the Arch `pkgver()` derive
from the same value. The app shows its version in the Help window. Bump the
version only with `./scripts/bump-version.sh x|y|z|x.y.z` (`--dry-run` to
preview; `x.y.z` sets the version explicitly) —
never by editing `Cargo.toml` by hand.

## Quick local builds (single platform)

On a machine with the toolchain installed no Docker is needed — each platform
has its own script with environment checks (shared steps live in
`scripts/build-lib.sh`: npm, frontend, plugin fetch, packing):

```bash
./scripts/build-linux.sh    # AppImage + deb
./scripts/build-arch.sh     # pacman package (+ install.sh)
./scripts/build-windows.sh  # NSIS installer (cargo-xwin cross-build)
```

Each script builds only its platform into its own `CARGO_TARGET_DIR`, packs
the same tarballs as the release pipeline (table below) into `build/`, and
prints status lines only — step logs are in `target/build-logs/`. A missing
tool fails fast with the tool name.

## Release builds (all platforms)

```bash
./scripts/build-release.sh
```

The CI orchestrator: shared prep once (npm, frontend), then the three platform
scripts above run **in parallel** with `ST_SKIP_NPM`/`ST_SKIP_FRONTEND` set,
each with its own `CARGO_TARGET_DIR` (`target/build-linux`, `target/build-arch`,
`target/build-win`), so the steps never invalidate each other's caches. Step
logs are in `target/build-logs/`. Release profile uses thin LTO (fast links,
small binary). Artifacts go to `build/` in the repository root:

| File | Content |
|---|---|
| `build/stream-tracker-<ver>-linux-x86_64-appimage.tar.gz` | AppImage |
| `build/stream-tracker-<ver>-linux-x86_64-deb.tar.gz` | deb package |
| `build/stream-tracker-<ver>-linux-x86_64-pacman.tar.gz` | Arch package `stream-tracker-git-*.pkg.tar.zst` + **`install.sh` next to it** |
| `build/stream-tracker-<ver>-windows-x86_64-nsis.tar.gz` | Windows NSIS installer (cross-build) |

Installing from the Arch archive: unpack, `./install.sh` (it is
`sudo pacman -U`); removal — `./install.sh remove` or
`sudo pacman -Rns stream-tracker-git`. Double-clicking a `.pkg.tar.zst` does
not install anything: the file opens in an archive manager (it is a tarball,
not an installer like `.deb`/`.AppImage`).

## Releases (GitHub Actions)

Publishing builds to a GitHub release is manual only: Actions → **Release** →
Run workflow (`.github/workflows/release.yml`, self-hosted runner).

Launch parameters:

| Parameter | Meaning |
|---|---|
| `tag` | release tag (default: `v<version>` from `Cargo.toml`) |
| `release_type` | **`full`** — a full release (marked as latest) or **`pre-release`** — a pre-release (marked in GitHub as pre-release, does not become latest) |

### Release notes

Every version change adds a `CHANGELOG.md` section listing the changes with
their task references (`#N`). `scripts/release-notes.sh <x.y.z>` prints the
section of a version (a missing section is an error); `scripts/publish-release.sh`
publishes exactly that section as the GitHub release message.

### Build environment (Docker)

The runner only needs Docker: the workflow builds **one** build image
(`packaging/ci/Dockerfile`; base — Arch: native makepkg, cmake/ninja for
whisper.cpp, GStreamer plugin dependencies match the bundled plugins; NSIS
comes from a Debian package) and
works in **one** container `stream-tracker-builder` via `docker exec`. The
container is **stopped, never removed** (`docker stop`) — and all download
caches live in named volumes (`cargo` registry and git, `npm`, `cargo-xwin`
SDK), so nothing is re-downloaded: neither between runs, nor after the
container or the image is recreated. Repeated builds are fast.

Inside the container `./scripts/build-release.sh` (build all platforms) and
`./scripts/publish-release.sh` (upload `build/*.tar.gz` to the release) run.
Locally `./scripts/build-release.sh` can be run without Docker — on an Arch
system with all dependencies.

## Arch Linux (pacman)

```bash
cd packaging/arch
makepkg -si
```

Builds and installs the `stream-tracker-git` package from the repository
working tree (including uncommitted changes; the version comes from git). The
media stack is the system packages `gst-plugins-{base,good,bad}` and
`gst-libav`; only the `asset://` plugin is embedded. Optional: `ffmpeg` (clip
export), `obs-studio` (recording integration).
Removal: `sudo pacman -Rns stream-tracker-git`.

## Windows cross-build from Linux

```bash
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin

NSISDIR=~/.local/nsis/usr/share/nsis \
  npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc
# result: target/x86_64-pc-windows-msvc/release/bundle/nsis/stream-tracker_*_x64-setup.exe
```

The GStreamer bundle is only needed for Linux (WebView2 on Windows encodes
video itself). The installer is unsigned when cross-built — that is expected.
