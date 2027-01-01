# Arch Linux / Omarchy package for xcp-manager.
#
# Build and install from a clone of the repository (no download needed):
#     git clone https://github.com/acebmxer/xcp-manager.git
#     cd xcp-manager
#     makepkg -si
#
# Remove it again with:  sudo pacman -R xcp-manager

pkgname=xcp-manager
pkgver=0.2.0
pkgrel=1
pkgdesc="Simple desktop console for XCP-ng pools: browse servers and VMs, use their consoles, start, shut down, reboot, suspend"
arch=('x86_64' 'aarch64')
url="https://github.com/acebmxer/xcp-manager"
license=('MIT' 'OFL-1.1')
depends=(
  'gcc-libs' 'glibc' 'openssl'
  'libxkbcommon' 'libxkbcommon-x11' 'wayland' 'libx11' 'libxcursor' 'libxrandr' 'libxi'
  'vulkan-icd-loader' 'mesa' 'fontconfig'
  'hicolor-icon-theme'
)
makedepends=('cargo' 'pkgconf')
options=('!lto' '!debug')
source=()
sha256sums=()

# Builds the checkout this PKGBUILD sits in.
_src() { echo "$startdir"; }

prepare() {
  cd "$(_src)"
  export RUSTUP_TOOLCHAIN=stable
  cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}

build() {
  cd "$(_src)"
  export RUSTUP_TOOLCHAIN=stable
  export CARGO_TARGET_DIR="$srcdir/target"
  cargo build --frozen --release
}

package() {
  cd "$(_src)"
  install -Dm755 "$srcdir/target/release/xcp-manager" "$pkgdir/usr/bin/xcp-manager"
  install -Dm644 packaging/xcp-manager.desktop "$pkgdir/usr/share/applications/xcp-manager.desktop"
  install -Dm644 packaging/xcp-manager.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/xcp-manager.svg"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 assets/fonts/LICENSE-Inter.txt "$pkgdir/usr/share/licenses/$pkgname/LICENSE-Inter.txt"
  install -Dm644 assets/fonts/LICENSE-NerdFontsSymbols.txt "$pkgdir/usr/share/licenses/$pkgname/LICENSE-NerdFontsSymbols.txt"
  install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
}
