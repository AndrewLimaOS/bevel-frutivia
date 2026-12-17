#!/bin/sh
# Empacota o binário portátil (build-portable.sh) em .deb e tarball genérico.
#
#   sh platform/linux/packaging/package.sh [caminho-do-binário]
#
# Sem argumento usa target/portable/bevel-linux-<versão>-x86_64-glibc2.31.
# Saída em target/portable/dist/: .deb (Debian/Ubuntu/Mint/Frutivia),
# tarball (qualquer distro x86_64 com glibc >= 2.31 e libX11.so.6) e
# SHA256SUMS. O .rpm (packaging/rpm/) e o PKGBUILD (packaging/arch/)
# consomem o mesmo tarball. Nada aqui publica release: só gera arquivos.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/../../.." && pwd)
VERSION=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$REPO/Cargo.toml" | head -1)
BIN="${1:-$REPO/target/portable/bevel-linux-$VERSION-x86_64-glibc2.31}"
DIST="$REPO/target/portable/dist"
STAGE="$DIST/stage"
PKG="bevel-frutivia-$VERSION-x86_64-linux"

[ -x "$BIN" ] || { echo "erro: binário não encontrado: $BIN (rode build-portable.sh)" >&2; exit 1; }
rm -rf "$STAGE"
mkdir -p "$DIST" "$STAGE/usr/bin" "$STAGE/usr/share/applications" \
    "$STAGE/usr/share/doc/bevel-frutivia" \
    "$STAGE/usr/share/cinnamon/applets"

install -m755 "$BIN" "$STAGE/usr/bin/bevel-linux"
install -m755 "$SCRIPT_DIR/bevel-frutivia" "$STAGE/usr/bin/bevel-frutivia"
install -m644 "$SCRIPT_DIR/frutivia/bevel-frutivia.desktop" \
    "$STAGE/usr/share/applications/bevel-frutivia.desktop"
cp -r "$SCRIPT_DIR/cinnamon/bevel-frutivia@andrewlima" \
    "$STAGE/usr/share/cinnamon/applets/"
install -m644 "$REPO/platform/linux/README.md" \
    "$STAGE/usr/share/doc/bevel-frutivia/README-linux.md"
install -m644 "$REPO/LICENSE" "$STAGE/usr/share/doc/bevel-frutivia/LICENSE"
# Normaliza permissões (a máquina de build pode ter umask restritivo;
# o dpkg-deb recusa DEBIAN/ fora de 0755–0775).
find "$STAGE" -type d -exec chmod 755 {} +
find "$STAGE" -type f -exec chmod a+r {} +
chmod 755 "$STAGE/usr/bin/bevel-linux" "$STAGE/usr/bin/bevel-frutivia"

# --- tarball genérico (árvore usr/ + install.sh) ---
TAR_STAGE="$DIST/$PKG"
rm -rf "$TAR_STAGE"
mkdir -p "$TAR_STAGE"
cp -r "$STAGE/usr" "$TAR_STAGE/"
cat > "$TAR_STAGE/install.sh" <<'EOF'
#!/bin/sh
# Instala sob $PREFIX (padrão /usr/local). Requer glibc >= 2.31 e libX11.so.6.
set -eu
PREFIX="${PREFIX:-/usr/local}"
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" \
    "$PREFIX/share/doc/bevel-frutivia" "$PREFIX/share/cinnamon/applets"
install -m755 "$HERE/usr/bin/bevel-linux" "$PREFIX/bin/bevel-linux"
install -m755 "$HERE/usr/bin/bevel-frutivia" "$PREFIX/bin/bevel-frutivia"
install -m644 "$HERE/usr/share/applications/bevel-frutivia.desktop" \
    "$PREFIX/share/applications/"
cp -r "$HERE/usr/share/cinnamon/applets/bevel-frutivia@andrewlima" \
    "$PREFIX/share/cinnamon/applets/"
install -m644 "$HERE/usr/share/doc/bevel-frutivia/README-linux.md" \
    "$HERE/usr/share/doc/bevel-frutivia/LICENSE" \
    "$PREFIX/share/doc/bevel-frutivia/"
echo "instalado em $PREFIX/bin/bevel-linux"
EOF
chmod +x "$TAR_STAGE/install.sh"
tar -C "$DIST" -czf "$DIST/$PKG.tar.gz" "$PKG"
rm -rf "$TAR_STAGE"

# --- .deb ---
if command -v dpkg-deb >/dev/null 2>&1; then
    mkdir -p "$STAGE/DEBIAN"
    cat > "$STAGE/DEBIAN/control" <<EOF
Package: bevel-frutivia
Version: $VERSION
Section: x11
Priority: optional
Architecture: amd64
Depends: libc6 (>= 2.31), libx11-6
Maintainer: Andrew Lima
Homepage: https://github.com/AndrewLimaOS/bevel-frutivia
Description: Bevel Frutivia classic taskbar for Linux
 The classic Windows-era taskbar (95/98/2000/XP/Vista/7 looks) and the
 Frutivia glass flavor as a resident Linux panel: EWMH strut on X11,
 layer-shell on Wayland compositors that offer it (KWin, wlroots),
 XWayland fallback where they do not (GNOME/Mutter, Cinnamon Wayland).
EOF
    chmod 755 "$STAGE/DEBIAN" "$STAGE/DEBIAN/control"
    dpkg-deb --build --root-owner-group "$STAGE" \
        "$DIST/bevel-frutivia_${VERSION}_amd64.deb" >/dev/null
else
    echo "aviso: dpkg-deb ausente, .deb não gerado" >&2
fi
rm -rf "$STAGE"

cd "$DIST" && sha256sum bevel-frutivia* > SHA256SUMS
ls -la "$DIST"
