#!/bin/sh
# SPDX-License-Identifier: MIT
# Builds the Debian package (arm64, static musl binary).  packaging/build-deb.sh [--revision rev1]
# Needs the aarch64-unknown-linux-musl Rust target, zig and cargo-zigbuild (the C of aws-lc-sys is built by zig).
# Output: dist/ZeroTorrent_<version>_<revision>_arm64.deb
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
CARGO=${CARGO:-cargo}
REVISION=rev1
while [ $# -gt 0 ]; do
    case "$1" in
        --revision) shift; REVISION=$1 ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)
[ -n "$VERSION" ] || { echo "cannot read the version from Cargo.toml" >&2; exit 1; }
APP=zerotorrent
NAME=ZeroTorrent_${VERSION}_${REVISION}_arm64
STAGE="$ROOT/dist/deb/$NAME"
OUT="$ROOT/dist/$NAME.deb"

(cd "$ROOT" && "$CARGO" zigbuild --release --target aarch64-unknown-linux-musl -p zerotorrent-app)
BIN="$ROOT/target/aarch64-unknown-linux-musl/release/$APP"
[ -x "$BIN" ] || { echo "missing $BIN" >&2; exit 1; }
# a static binary does not depend on the device's glibc
if file "$BIN" | grep -q "dynamically linked"; then
    echo "$BIN is dynamically linked: expected a static musl binary" >&2; exit 1
fi
[ -f "$ROOT/packaging/icon.png" ] || python3 "$ROOT/tools/make_icon.py"

DOC="$STAGE/usr/share/doc/$APP"
rm -rf "$STAGE"
install -d -m 755 "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/APPLaunch/applications" \
    "$STAGE/usr/share/APPLaunch/share/images" "$DOC"
install -m 755 "$BIN" "$STAGE/usr/bin/$APP"
install -m 644 "$ROOT/assets/images/$APP.png" "$STAGE/usr/share/APPLaunch/share/images/$APP.png"
# Background: downloads go on with the screen off or behind another app (Gh0st OS would freeze the app otherwise)
cat > "$STAGE/usr/share/APPLaunch/applications/$APP.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=ZeroTorrent
Comment=Lightweight BitTorrent client
Exec=/usr/bin/$APP
X-Gh0st-Permissions=network
X-Gh0st-Background=true
Icon=share/images/$APP.png
Terminal=false
Categories=Network;FileTransfer;
StartupNotify=false
DESKTOP
chmod 644 "$STAGE/usr/share/APPLaunch/applications/$APP.desktop"
install -m 644 "$ROOT/README.md" "$ROOT/THIRD_PARTY.md" "$DOC/"
install -m 644 "$ROOT/LICENSE" "$DOC/copyright"

SIZE=$(du -sk --exclude=DEBIAN "$STAGE" | cut -f1)
cat > "$STAGE/DEBIAN/control" <<CONTROL
Package: $APP
Version: ${VERSION}-${REVISION}
Architecture: arm64
Maintainer: sukoshi1507 <17269210+sukoshi1507@users.noreply.github.com>
Installed-Size: ${SIZE}
Section: net
Priority: optional
Depends: fonts-noto-cjk
Recommends: pipewire-bin | alsa-utils
Description: Lightweight BitTorrent client for the CardputerZero
 Downloads and shares torrents on the CardputerZero from the built-in
 keyboard: type a magnet link or drop a .torrent file in
 ~/Downloads/torrents/watch. Transfers go on with the screen off. Speed
 limits, peers and port in the settings; a help demo with its own chiptune.
 Engine: librqbit. Statically linked Rust build.
CONTROL
mkdir -p "$ROOT/dist"
dpkg-deb --root-owner-group --build "$STAGE" "$OUT"
echo "== done: $OUT"
