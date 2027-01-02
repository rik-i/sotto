# Building Sotto for Astra Linux 1.7

[Русский](ru/astra-build.md)

Target: **Astra Linux Special Edition 1.7.6.15** (x86-64, Debian 10 buster base, glibc 2.28).

## Why a separate build

Tauri 2 (wry) on Linux links against **WebKitGTK 4.1** (pkg-config `webkit2gtk-4.1`, API symbols ≥ 2.40) and **libsoup-3.0**. Astra 1.7 repositories have neither:

- `libwebkit2gtk-4.1-0` and `libsoup-3.0-0` are not found;
- only `libwebkit2gtk-4.0-37` exists (Astra's Debian 11 backport: 2.44.2, candidate 2.50.4) — that is the libsoup2 ABI, which Tauri 2 cannot use;
- `libayatana-appindicator3-1` is available (needed for the tray).

So `libsoup3` and `webkit2gtk-4.1` are built once from source into a private prefix `/opt/sotto-webkit`, and the app links against them. The binary stays on glibc 2.28, so the same `.deb` runs on Astra 1.7 and newer Astra releases.

Spec and open questions: `.scratch/linux-deb-astra/spec.md`.

## Requirements

- Astra 1.7.6.15 x86-64 with internet access and `sudo`;
- preferably 8+ cores, 8+ GB RAM (16 GB for linking), 20+ GB free disk;
- time: WebKitGTK build takes hours (one-off).

## 1. Check the base

```bash
ldd --version                                   # 2.28
pkg-config --modversion glib-2.0 gtk+-3.0 icu-uc
gcc --version                                   # WebKit 2.44 wants gcc >= 10 or clang >= 12
```

If `gcc` is older than 10, install a newer compiler from Astra repositories (e.g. `gcc-10 g++-10`) or build an older WebKitGTK branch (2.40/2.42 — not below 2.40).

## 2. Build packages

```bash
sudo apt update
sudo apt install -y build-essential cmake ninja-build gperf ruby python3 python3-pip \
  perl pkg-config flex bison gettext \
  libglib2.0-dev libgtk-3-dev libicu-dev libxml2-dev libxslt1-dev libsqlite3-dev \
  libpsl-dev libnghttp2-dev libbrotli-dev libidn2-dev libgnutls28-dev libgcrypt20-dev \
  libsecret-1-dev libhyphen-dev libwebp-dev libjpeg-dev libpng-dev libgif-dev \
  libx11-dev libxt-dev libwayland-dev libgbm-dev
```

libsoup3 needs a recent meson (buster ships an old one):

```bash
pip3 install --user meson
export PATH="$HOME/.local/bin:$PATH"
meson --version    # need >= 0.56, latest is better
```

## 3. libsoup3

```bash
mkdir -p ~/sotto-webkit-src && cd ~/sotto-webkit-src
wget https://download.gnome.org/sources/libsoup/3.4/libsoup-3.4.4.tar.xz
tar xf libsoup-3.4.4.tar.xz
cd libsoup-3.4.4

meson setup build --prefix=/opt/sotto-webkit --libdir=lib --buildtype=release \
  -Dintrospection=disabled -Dvapi=disabled -Dtls_check=false -Dsysprof=disabled
ninja -C build
sudo ninja -C build install
```

If `meson setup` complains about the GLib version, use an older libsoup branch (`3.0.x` or `3.2.x` from https://download.gnome.org/sources/libsoup/); it does not conflict with system `libsoup2.4`.

Verify:

```bash
PKG_CONFIG_PATH=/opt/sotto-webkit/lib/pkgconfig pkg-config --modversion libsoup-3.0
```

## 4. WebKitGTK 4.1

```bash
cd ~/sotto-webkit-src
wget https://webkitgtk.org/releases/webkitgtk-2.44.4.tar.xz
tar xf webkitgtk-2.44.4.tar.xz
cd webkitgtk-2.44.4

export PKG_CONFIG_PATH=/opt/sotto-webkit/lib/pkgconfig
export LD_LIBRARY_PATH=/opt/sotto-webkit/lib

cmake -S . -B build -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX=/opt/sotto-webkit \
  -DPORT=GTK -DUSE_GTK3=ON -DUSE_LIBSOUP3=ON \
  -DENABLE_DOCUMENTATION=OFF -DENABLE_INTROSPECTION=OFF \
  -DENABLE_WEBDRIVER=OFF -DENABLE_MINIBROWSER=OFF
```

Check that `cmake -LAH` reports `USE_LIBSOUP3:BOOL=ON` — that is what produces the libsoup3 `webkit2gtk-4.1` ABI.

Build (long; `-j` = number of cores):

```bash
ninja -C build -j"$(nproc)"
sudo ninja -C build install
```

Verify:

```bash
PKG_CONFIG_PATH=/opt/sotto-webkit/lib/pkgconfig pkg-config --modversion webkit2gtk-4.1
# must be >= 2.40
ldd /opt/sotto-webkit/lib/libwebkit2gtk-4.1.so.0 | grep -E "soup|glib|gtk"
```

## 5. Rust and Tauri CLI

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
cargo install tauri-cli --version "^2" --locked
```

## 6. Build Sotto

```bash
cd ~/src/sotto/crates/sotto-app/src-tauri      # path to your checkout
export PKG_CONFIG_PATH=/opt/sotto-webkit/lib/pkgconfig
export LD_LIBRARY_PATH=/opt/sotto-webkit/lib
export TAURI_SIGNING_PRIVATE_KEY="$(cat ../../../.updater/sotto-updater.key)"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="<key password or empty>"

cargo tauri build --bundles deb
```

The signing key is required because `createUpdaterArtifacts` is enabled. For a local build without update artifacts you may use any throwaway key (`cargo tauri signer generate`) — such a package will not update from releases.

Output: `target/release/bundle/deb/Sotto_<version>_amd64.deb`.

## 7. Dependencies and installing on target machines

Tauri writes `libwebkit2gtk-4.1-0` and `libsoup-3.0-0` into `Depends`, which do not exist in Astra 1.7, so `dpkg -i` will refuse until dependencies are satisfied. Install our runtime from `/opt/sotto-webkit` on the machines.

Inspect what the package requires:

```bash
dpkg-deb -I target/release/bundle/deb/Sotto_*_amd64.deb
```

Option "runtime as a separate package" (recommended for a fleet):

1. Build `sotto-webkit-runtime` from `/opt/sotto-webkit` (`dpkg-deb --build` over a dir with `DEBIAN/control`, files under `/opt/sotto-webkit`, `/etc/ld.so.conf.d/sotto-webkit.conf` containing `/opt/sotto-webkit/lib`, and `ldconfig` in `postinst`).
2. Patch the Sotto package control:
   ```bash
   mkdir pkg && dpkg-deb -R Sotto_<version>_amd64.deb pkg
   # in pkg/DEBIAN/control replace libwebkit2gtk-4.1-0 and libsoup-3.0-0 with sotto-webkit-runtime
   dpkg-deb -b pkg Sotto_<version>_amd64.deb
   ```
3. `sudo apt install ./sotto-webkit-runtime.deb ./Sotto_<version>_amd64.deb` (or via your internal repository).

Option "everything in one package": place `/opt/sotto-webkit` inside the Sotto `.deb` and drop the non-existent names from `Depends`; you still need `ldconfig`/`LD_LIBRARY_PATH` so the loader finds the libraries.

## 8. Verify on a clean Astra machine

```bash
sudo dpkg -i sotto-webkit-runtime.deb Sotto_*_amd64.deb
sotto &                    # or launch "Sotto" from the menu
ldd /usr/bin/sotto | grep "not found"   # must be empty
```

Check the tray icon, Ctrl+Shift+Space / Ctrl+Alt+Space shortcuts and test dictation in settings; pasting on X11 needs `xclip` or `xsel` (settings show a hint when missing).

## Notes

- Everything built lives in `/opt/sotto-webkit`; rebuilding the app after code changes only repeats step 6 — WebKit is not rebuilt.
- For GitHub CI: build WebKit once here and pass `/opt/sotto-webkit` as an archive; CI then builds only Rust inside an Astra 1.7-based container (GitHub-hosted jobs are capped at 6 hours, so a WebKit build does not fit).
- In Astra protected mode, installing packages not from the distribution repository may require administrator approval — check beforehand.
- If `libwebkit2gtk-4.1-0` ever appears in Astra repositories, skip this workaround and use the regular `cargo tauri build --bundles deb` on an Astra 1.7 base (see [platform-build.md](platform-build.md)).
