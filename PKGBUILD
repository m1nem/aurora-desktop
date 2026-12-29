# Maintainer: m1nem
pkgname=auroramp
pkgver=1.7.0
pkgrel=1
pkgdesc="Native pure-Rust desktop music player with synced lyrics, visualizer, and local library"
arch=('x86_64')
url="https://auroramp.vercel.app"
license=('MIT')
depends=('gcc-libs' 'glibc' 'alsa-lib' 'dbus' 'libxkbcommon' 'wayland' 'vulkan-icd-loader' 'libx11' 'libxcursor' 'libxi' 'libxrandr' 'fontconfig' 'freetype2' 'openssl' 'sqlite' 'xdg-utils')
makedepends=('rust>=1.88' 'pkgconf' 'perl' 'cmake')
optdepends=('yt-dlp: external YouTube search and downloads' 'ffmpeg: audio extraction for yt-dlp' 'pipewire: audio output' 'wireplumber: session manager')
source=("auroramp-${pkgver}.tar.gz")
sha256sums=('SKIP')

build() {
  cd "$srcdir/auroramp-$pkgver"
  export CARGO_TARGET_DIR="$srcdir/target"
  # makepkg's hardening flags may enable GCC LTO; keep bundled C archives
  # linkable by rust-lld alongside the Rust release LTO build.
  export CFLAGS="${CFLAGS//-flto=auto/}"
  export CXXFLAGS="${CXXFLAGS//-flto=auto/}"
  export LDFLAGS="${LDFLAGS//-flto=auto/}"
  cargo build --release --locked
}

package() {
  cd "$srcdir/auroramp-$pkgver"
  install -Dm755 "$srcdir/target/release/aurora-native" "$pkgdir/usr/bin/auroramp"
  install -Dm644 src/assets/icons/icon.png "$pkgdir/usr/share/pixmaps/app.auroramp.desktop.png"
  install -Dm644 src/assets/icons/logo.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/app.auroramp.desktop.svg"
  install -Dm644 packaging/flatpak/app.auroramp.desktop.desktop "$pkgdir/usr/share/applications/app.auroramp.desktop.desktop"
  install -Dm644 packaging/flatpak/app.auroramp.desktop.metainfo.xml "$pkgdir/usr/share/metainfo/app.auroramp.desktop.metainfo.xml"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
}
