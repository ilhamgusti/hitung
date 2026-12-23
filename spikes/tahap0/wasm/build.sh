#!/usr/bin/env bash
# build.sh <full|full-z|lite> — cetak: varian raw gzip brotli (byte)
set -euo pipefail
V=$1
HERE=$(cd "$(dirname "$0")" && pwd)
SRC=$HERE/src
OUT=$HERE/out/$V
COMMIT=8acc18ce5fe973333daad9ff05ecac34b98c2b56
export RUSTUP_TOOLCHAIN=1.100.1 MISE_TRUSTED_CONFIG_PATHS=$SRC CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}

if [ ! -d "$SRC/.git" ]; then
  git init -q "$SRC"
  git -C "$SRC" fetch -q --depth 1 https://github.com/PSU3D0/formualizer "$COMMIT"
  git -C "$SRC" checkout -q FETCH_HEAD
fi

ARGS=()
case $V in
  full) ;;
  full-z) export CARGO_PROFILE_RELEASE_OPT_LEVEL=z ;;
  lite)
    export CARGO_PROFILE_RELEASE_OPT_LEVEL=z
    ARGS=(-- --no-default-features --features console_panic,json)
    trap 'git -C "$SRC" apply -R "$HERE/lite.patch"' EXIT
    git -C "$SRC" apply "$HERE/lite.patch"
    ;;
  *) echo "varian tidak dikenal: $V" >&2; exit 2 ;;
esac

mkdir -p "$OUT"
(cd "$SRC/bindings/wasm" && wasm-pack build --target nodejs --release --no-opt --out-dir "$OUT" "${ARGS[@]}") >&2
W=$OUT/formualizer_wasm_bg.wasm
npx --yes -p binaryen wasm-opt -Oz --enable-bulk-memory --enable-bulk-memory-opt --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue --enable-call-indirect-overlong "$W" -o "$W.opt" >&2
mv "$W.opt" "$W"
node "$HERE/cek.cjs" "$V" >&2
gzip -9 -k -f "$W"; brotli -q 11 -k -f "$W"
echo "$V $(stat -c %s "$W") $(stat -c %s "$W.gz") $(stat -c %s "$W.br")"
