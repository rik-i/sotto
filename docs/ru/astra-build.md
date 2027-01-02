# Сборка Sotto для Astra Linux 1.7

[English](../astra-build.md)

Инструкция для **Astra Linux Special Edition 1.7.6.15** (x86-64, база Debian 10 buster, glibc 2.28).

## Почему нужна отдельная сборка

Tauri 2 (wry) на Linux линкуется с **WebKitGTK 4.1** (pkg-config `webkit2gtk-4.1`, символы API ≥ 2.40) и с **libsoup-3.0**. В репозиториях Astra 1.7 их нет:

- `libwebkit2gtk-4.1-0` и `libsoup-3.0-0` — пакеты не найдены;
- есть только `libwebkit2gtk-4.0-37` (собран Astra из Debian 11: 2.44.2, кандидат 2.50.4) — ветка на libsoup2, Tauri 2 с ней не работает;
- `libayatana-appindicator3-1` есть (нужен для tray).

Поэтому `libsoup3` и `webkit2gtk-4.1` собираются из исходников **один раз** в отдельный префикс `/opt/sotto-webkit`, и с ними линкуется приложение. Бинарь остаётся на glibc 2.28, значит один и тот же `.deb` запускается и на Astra 1.7, и на новых версиях Astra.

Спека и открытые вопросы: `.scratch/linux-deb-astra/spec.md`.

## Что понадобится

- Astra 1.7.6.15 x86-64 с доступом в интернет и `sudo`;
- желательно 8+ ядер, 8+ ГБ RAM (16 ГБ лучше — линковка WebKit требует памяти), 20+ ГБ свободного диска;
- время: сборка WebKitGTK — от нескольких часов (один раз).

## 1. Проверка базы

```bash
ldd --version                                   # 2.28
pkg-config --modversion glib-2.0 gtk+-3.0 icu-uc
gcc --version                                   # WebKit 2.44 хочет gcc >= 10 или clang >= 12
```

Фактические версии на Astra 1.7.6.15: GLib **2.58.3**, ICU **63.1**, `libgtk-3-dev` 3.24.30 доступен в репозитории. `libwebkit2gtk-4.0-dev` (2.50.4) в репозитории есть, но это ветка 4.0 на libsoup2 — для Tauri 2 не подходит. Так как libsoup3 и WebKit 2.44 требуют GLib ≥ 2.70, сначала собирается новый GLib в `/opt/sotto-webkit`.

Если `gcc` старее 10, поставьте более новый компилятор из репозиториев Astra (например, `gcc-10 g++-10`), либо соберите более старую ветку WebKitGTK (2.40/2.42) — но не ниже 2.40.

## 2. Пакеты для сборки

```bash
sudo apt update
sudo apt install -y build-essential cmake ninja-build gperf ruby python3 python3-pip \
  perl pkg-config flex bison gettext \
  libglib2.0-dev libgtk-3-dev libicu-dev libxml2-dev libxslt1-dev libsqlite3-dev \
  libpsl-dev libnghttp2-dev libbrotli-dev libidn2-dev libgnutls28-dev libgcrypt20-dev \
  libsecret-1-dev libhyphen-dev libwebp-dev libjpeg-dev libpng-dev libgif-dev \
  libx11-dev libxt-dev libwayland-dev libgbm-dev \
  libffi-dev libpcre2-dev libmount-dev libselinux1-dev zlib1g-dev
```

Для сборки libsoup3 нужен свежий meson (в buster он старый):

```bash
pip3 install --user meson
export PATH="$HOME/.local/bin:$PATH"
meson --version    # нужен >= 0.56 (лучше свежий)
```

## 3. GLib 2.76

Системная GLib 2.58 слишком стара для libsoup3 (нужно ≥ 2.70), поэтому собираем её в тот же префикс. ABI GLib совместим вперёд: системные GTK и приложения продолжают работать с новой GLib из `/opt/sotto-webkit`.

```bash
cd ~/sotto-webkit-src
wget https://download.gnome.org/sources/glib/2.76/glib-2.76.6.tar.xz
tar xf glib-2.76.6.tar.xz
cd glib-2.76.6

meson setup build --prefix=/opt/sotto-webkit --libdir=lib --buildtype=release \
  -Dintrospection=disabled -Dtests=false -Dman-pages=disabled -Dnls=disabled
ninja -C build
sudo ninja -C build install
```

Проверка (важно, чтобы `pkg-config` видел именно нашу версию):

```bash
PKG_CONFIG_PATH=/opt/sotto-webkit/lib/pkgconfig pkg-config --modversion glib-2.0   # 2.76.x
```

## 4. libsoup3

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

Если `meson setup` жалуется на GLib, проверьте, что в `PKG_CONFIG_PATH` первой идёт `/opt/sotto-webkit/lib/pkgconfig` (там GLib 2.76). Системный `libsoup2.4` этой ветке не мешает.

Проверка:

```bash
PKG_CONFIG_PATH=/opt/sotto-webkit/lib/pkgconfig pkg-config --modversion libsoup-3.0
```

## 5. WebKitGTK 4.1

```bash
cd ~/sotto-webkit-src
wget https://webkitgtk.org/releases/webkitgtk-2.44.4.tar.xz
tar xf webkitgtk-2.44.4.tar.xz
cd webkitgtk-2.44.4

export PKG_CONFIG_PATH=/opt/sotto-webkit/lib/pkgconfig
export LD_LIBRARY_PATH=/opt/sotto-webkit/lib
# cmake должен увидеть нашу GLib 2.76 и libsoup3:
pkg-config --modversion glib-2.0 libsoup-3.0

cmake -S . -B build -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX=/opt/sotto-webkit \
  -DPORT=GTK -DUSE_GTK3=ON -DUSE_LIBSOUP3=ON \
  -DENABLE_DOCUMENTATION=OFF -DENABLE_INTROSPECTION=OFF \
  -DENABLE_WEBDRIVER=OFF -DENABLE_MINIBROWSER=OFF
```

Проверьте, что в выводе `cmake -LAH` есть `USE_LIBSOUP3:BOOL=ON` — именно он даёт ABI `webkit2gtk-4.1` на libsoup3.

Сборка (долгая; `-j` по числу ядер):

```bash
ninja -C build -j"$(nproc)"
sudo ninja -C build install
```

Проверка:

```bash
PKG_CONFIG_PATH=/opt/sotto-webkit/lib/pkgconfig pkg-config --modversion webkit2gtk-4.1
# должно быть >= 2.40
ldd /opt/sotto-webkit/lib/libwebkit2gtk-4.1.so.0 | grep -E "soup|glib|gtk"
```

## 6. Rust и Tauri CLI

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
cargo install tauri-cli --version "^2" --locked
```

## 7. Сборка Sotto

```bash
cd ~/src/sotto/crates/sotto-app/src-tauri      # путь к своему checkout
export PKG_CONFIG_PATH=/opt/sotto-webkit/lib/pkgconfig
export LD_LIBRARY_PATH=/opt/sotto-webkit/lib
export TAURI_SIGNING_PRIVATE_KEY="$(cat ../../../.updater/sotto-updater.key)"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="<пароль ключа или пусто>"

cargo tauri build --bundles deb
```

Ключ подписи обязателен: в конфигурации включён `createUpdaterArtifacts`. Для сборки без артефактов обновления можно временно выставить `TAURI_SIGNING_PRIVATE_KEY` любым тестовым ключом (`cargo tauri signer generate`) — такой пакет не сможет обновляться из релизов.

Пакет: `target/release/bundle/deb/Sotto_<версия>_amd64.deb`.

## 8. Зависимости и установка на целевую машину

Tauri пишет в `Depends` пакета имена `libwebkit2gtk-4.1-0` и `libsoup-3.0-0`, которых в Astra 1.7 нет — `dpkg -i` откажется ставить пакет, пока зависимости не разрешены. Нужно поставить на машины наш runtime из `/opt/sotto-webkit`.

Проверить, что требует пакет:

```bash
dpkg-deb -I target/release/bundle/deb/Sotto_*_amd64.deb
```

Вариант «runtime отдельным пакетом» (рекомендуется для парка машин):

1. Собрать `sotto-webkit-runtime` из `/opt/sotto-webkit` (`dpkg-deb --build` по каталогу с `DEBIAN/control`, файлами в `/opt/sotto-webkit` и файлом `/etc/ld.so.conf.d/sotto-webkit.conf` со строкой `/opt/sotto-webkit/lib`, в `postinst` — `ldconfig`).
2. У `.deb` Sotto поправить control:
   ```bash
   mkdir pkg && dpkg-deb -R Sotto_<версия>_amd64.deb pkg
   # в pkg/DEBIAN/control заменить libwebkit2gtk-4.1-0 и libsoup-3.0-0 на sotto-webkit-runtime
   dpkg-deb -b pkg Sotto_<версия>_amd64.deb
   ```
3. `sudo apt install ./sotto-webkit-runtime.deb ./Sotto_<версия>_amd64.deb` (или через ваш внутренний репозиторий).

Вариант «всё в одном пакете»: положить `/opt/sotto-webkit` внутрь `.deb` Sotto и убрать из `Depends` несуществующие имена; при этом всё равно нужен `ldconfig`/`LD_LIBRARY_PATH`, чтобы загрузчик нашёл библиотеки.

## 9. Проверка на чистой Astra

```bash
sudo dpkg -i sotto-webkit-runtime.deb Sotto_*_amd64.deb
sotto &                    # или запуск из меню «Sotto»
ldd /usr/bin/sotto | grep "not found"   # должно быть пусто
```

Проверьте tray-иконку, шорткаты Ctrl+Shift+Space / Ctrl+Alt+Space, проверку диктовки в настройках; для вставки текста по X11 нужен `xclip` или `xsel` (в настройках без них показывается подсказка).

## Заметки

- Всё собранное лежит в `/opt/sotto-webkit`; чтобы пересобрать приложение после обновления кода, достаточно повторить шаг 7 — WebKit пересобирать не нужно.
- Для GitHub CI: WebKit один раз собирается здесь, а в CI можно передать `/opt/sotto-webkit` архивом и собирать только Rust в контейнере на базе Astra 1.7 (у GitHub-раннеров лимит job 6 часов, сборка WebKit туда не влезает).
- В защищённом режиме Astra установка пакетов не из репозитория дистрибутива может требовать разрешения администратора — уточните заранее.
- Если в репозиториях Astra когда-нибудь появится `libwebkit2gtk-4.1-0`, этот обход не нужен: достаточно обычной сборки `cargo tauri build --bundles deb` в окружении Astra 1.7 (см. [platform-build.md](platform-build.md)).
