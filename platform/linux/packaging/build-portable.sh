#!/bin/sh
# Build portátil do bevel-linux mirando uma glibc antiga (padrão: 2.31).
#
# Por quê: um `cargo build --release` comum linka contra a glibc da máquina
# de build (nesta VM, 2.39) e o binário não carrega em Debian 12 (2.36) nem
# Ubuntu 22.04 (2.35). Aqui quem linka é o `zig cc`, que traz stubs
# versionados da glibc e aceita `-target x86_64-linux-gnu.<versão>`: todo
# símbolo fica limitado àquela versão, e o teto é conferido no fim com
# objdump — se passar do alvo, o script falha.
#
# O libX11 é o único link direto do código (`#[link(name = "X11")]` em
# src/x11.rs; libXtst/libXrandr são dlopen e o Wayland é wire manual, sem
# libwayland). Como o zig não traz stub de libX11 e linkar contra o
# libX11.so do sistema misturaria a glibc dele, o script gera um stub
# mínimo (só os nomes que src/x11.rs declara, SONAME libX11.so.6) e linka
# contra ele: em runtime quem resolve é o libX11.so.6 real da distro,
# que não usa versionamento de símbolos. Assim nem libx11-dev é preciso
# na máquina de build.
#
# Uso:
#   ZIG=/caminho/zig sh platform/linux/packaging/build-portable.sh
#   BEVEL_GLIBC=2.35 sh platform/linux/packaging/build-portable.sh
# Saída: target/portable/bevel-linux-<versão>-x86_64-glibc<alvo> (stripado)
# Requer: cargo/rustc com o target x86_64-unknown-linux-gnu e zig no PATH
# (ou $ZIG). Nada é instalado no sistema.
set -eu

GLIBC="${BEVEL_GLIBC:-2.31}"
ZIG="${ZIG:-zig}"
SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(CDPATH= cd -- "$SCRIPT_DIR/../../.." && pwd)
WORK="$REPO/target/portable"
VERSION=$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$REPO/Cargo.toml" | head -1)
OUT="$WORK/bevel-linux-$VERSION-x86_64-glibc$GLIBC"

command -v "$ZIG" >/dev/null 2>&1 || {
    echo "erro: zig não encontrado (defina ZIG=/caminho/zig)" >&2
    exit 1
}
mkdir -p "$WORK/stub"

# Stub do libX11: os nomes saem do próprio src/x11.rs, para não driftar.
awk '/#\[link\(name = "X11"\)\]/{f=1;next} f&&/^\}/{exit} f' \
    "$REPO/platform/linux/src/x11.rs" \
    | grep -o 'fn [A-Za-z_][A-Za-z0-9_]*' | sed 's/^fn //' | sort -u \
    > "$WORK/stub/symbols.txt"
[ -s "$WORK/stub/symbols.txt" ] || { echo "erro: nenhum símbolo X11 extraído" >&2; exit 1; }
while read -r sym; do echo "void $sym(void) {}"; done \
    < "$WORK/stub/symbols.txt" > "$WORK/stub/stub.c"
"$ZIG" cc -target "x86_64-linux-gnu.$GLIBC" -shared \
    -Wl,-soname,libX11.so.6 "$WORK/stub/stub.c" -o "$WORK/stub/libX11.so"

# Wrapper de linker para o cargo: zig cc com o alvo e o stub na frente.
cat > "$WORK/zigcc.sh" <<EOF
#!/bin/sh
exec "$ZIG" cc -target x86_64-linux-gnu.$GLIBC -L"$WORK/stub" "\$@"
EOF
chmod +x "$WORK/zigcc.sh"

cd "$REPO"
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$WORK/zigcc.sh" \
    cargo build --release -p bevel-linux \
    --target x86_64-unknown-linux-gnu ${BEVEL_JOBS:+-j "$BEVEL_JOBS"}

BIN="$REPO/target/x86_64-unknown-linux-gnu/release/bevel-linux"
cp "$BIN" "$OUT"
"$ZIG" objcopy --strip-all "$OUT" 2>/dev/null || strip "$OUT" || true

# Prova do teto: maior GLIBC_x.y referenciado não pode passar do alvo.
CEILING=$(objdump -T "$OUT" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1)
echo "binário: $OUT"
echo "DT_NEEDED:"; readelf -d "$OUT" | grep NEEDED || true
echo "teto de glibc: ${CEILING:-nenhum} (alvo: GLIBC_$GLIBC)"
HIGHEST=$(printf 'GLIBC_%s\n%s\n' "$GLIBC" "$CEILING" | sort -V | tail -1)
if [ "$HIGHEST" != "GLIBC_$GLIBC" ]; then
    echo "erro: teto $CEILING acima do alvo GLIBC_$GLIBC" >&2
    exit 1
fi
