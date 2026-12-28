# Maintainer: m1nem
pkgname=auroramp
pkgver=1.7.0
pkgrel=1
pkgdesc="Native pure-Rust desktop music player with synced lyrics, visualizer, and local library"
arch=('x86_64' 'aarch64')
url="https://auroramp.vercel.app"
license=('MIT')
depends=('gcc-libs' 'glibc' 'alsa-lib' 'libxkbcommon' 'wayland' 'vulkan-icd-loader' 'libx11' 'libxcursor' 'libxi' 'libxrandr' 'fontconfig' 'freetype2' 'openssl' 'sqlite' 'xdg-utils' 'dbus')
makedepends=('cargo' 'rust>=1.88' 'pkgconf')
optdepends=('yt-dlp: external YouTube search and downloads' 'ffmpeg: audio extraction for yt-dlp' 'pipewire: audio output' 'wireplumber: session manager')
source=()
sha256sums=()

build() {
  cd "$srcdir/$pkgname"
  export CARGO_TARGET_DIR="$srcdir/target"
  cargo build --release --locked
}

package() {
  cd "$srcdir/$pkgname"
  install -Dm755 "$srcdir/target/release/aurora-native" "$pkgdir/usr/bin/auroramp"
  install -Dm644 src/assets/icons/icon.png "$pkgdir/usr/share/pixmaps/app.auroramp.desktop.png"
  install -Dm644 src/assets/icons/logo.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/app.auroramp.desktop.svg"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
  install -Dm644 <<'DESKTOP' "$pkgdir/usr/share/applications/app.auroramp.desktop.desktop"
[Desktop Entry]
Type=Application
Name=AuroraMP
GenericName=Music Player
Comment=Native pure-Rust desktop music player with synced lyrics and visualizer
Exec=auroramp %U
Icon=app.auroramp.desktop
Terminal=false
Categories=AudioVideo;Audio;Player;
MimeType=audio/mpeg;audio/flac;audio/ogg;audio/wav;audio/x-wav;audio/mp4;audio/aac;audio/opus;audio/webm;
StartupWMClass=app.auroramp.desktop
DESKTOP
}
