#!/bin/sh
# Builds dist/Parabole-<version>-x86_64.AppImage with libmpv bundled (linuxdeploy). Linux only.
# Needs: libmpv-dev + windowing dev packages (see ci.yml), curl, imagemagick, and FUSE or APPIMAGE_EXTRACT_AND_RUN=1.
set -eu
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH=${ARCH:-x86_64}
export ARCH APPIMAGE_EXTRACT_AND_RUN=1

cargo build --release ${CARGO_FLAGS:-}
rm -rf dist AppDir && mkdir -p dist
TOOLS=$(mktemp -d)
curl -sSfL -o "$TOOLS/linuxdeploy" \
  "https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-$ARCH.AppImage"
chmod +x "$TOOLS/linuxdeploy"
set --
for f in packaging/icons/linux/*.png; do set -- "$@" --icon-file "$f"; done

# linuxdeploy follows ldd, so libmpv and its dependencies land in AppDir/usr/lib.
# GL/EGL/Vulkan drivers are on linuxdeploy's excludelist and must come from the host.
"$TOOLS/linuxdeploy" --appdir AppDir \
  --executable target/release/parabole \
  --desktop-file packaging/parabole.desktop \
  "$@" --icon-filename parabole \
  --output appimage
mv Parabole-*.AppImage "dist/Parabole-$VERSION-$ARCH.AppImage"
echo "built dist/Parabole-$VERSION-$ARCH.AppImage"

# tar.gz: the AppDir as is (libmpv bundled), runnable via usr/bin/parabole.
tar -czf "dist/Parabole-$VERSION-linux-$ARCH.tar.gz" --transform 's|^AppDir|Parabole|' AppDir

# .deb: same tree under /opt/parabole. A pre-release needs "~" so the stable sorts after it.
DEBVER=$(printf '%s' "$VERSION" | sed 's/-/~/')
dpkg --compare-versions "$DEBVER" lt "${VERSION%%-*}" || [ "$DEBVER" = "$VERSION" ] || { echo "bad deb version $DEBVER"; exit 1; }
case $ARCH in x86_64) DEBARCH=amd64 ;; aarch64) DEBARCH=arm64 ;; *) DEBARCH=$ARCH ;; esac
PKG=$(mktemp -d)
mkdir -p "$PKG/opt" "$PKG/usr/bin" "$PKG/usr/share/applications" "$PKG/DEBIAN"
cp -R AppDir "$PKG/opt/parabole"
ln -s /opt/parabole/usr/bin/parabole "$PKG/usr/bin/parabole"
cp -R AppDir/usr/share/icons "$PKG/usr/share/icons"
cp packaging/parabole.desktop "$PKG/usr/share/applications/parabole.desktop"
cat > "$PKG/DEBIAN/control" <<CTRL
Package: parabole
Version: $DEBVER
Architecture: $DEBARCH
Maintainer: Anis Abdellatif <noreply@users.noreply.github.com>
Section: video
Depends: libfontconfig1, libgl1, libegl1, libxkbcommon0, libx11-6, libharfbuzz0b, libasound2 | libasound2t64, libjack-jackd2-0, libusb-1.0-0, libfribidi0
Priority: optional
Homepage: https://github.com/AnisAbdellatif/parabole
Description: IPTV player
 Browse and play IPTV playlists and Xtream sources.
CTRL
dpkg-deb --root-owner-group --build "$PKG" "dist/Parabole-$VERSION-$DEBARCH.deb" >/dev/null
echo "built dist/Parabole-$VERSION-$DEBARCH.deb and the tar.gz"
