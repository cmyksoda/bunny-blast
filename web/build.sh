#!/bin/sh
# Builds the play page's NES (takes up to 2 GB of memory). SYSROOT: a Rust sysroot with the wasm32-unknown-unknown library.
set -e
cd "$(dirname "$0")"
tools=../project-data/tools/wasm
core=tetanes-core-1.0.0
if [ ! -f $tools/$core/patched ]; then
    mkdir -p $tools
    rm -rf ${tools:?}/$core
    curl -sfL https://static.crates.io/crates/tetanes-core/$core.crate | tar xz -C $tools
    patch -d $tools/$core -p1 < tetanes-core.patch
    touch $tools/$core/patched
fi
# Panic messages hold file paths; the page doesn't need to say where they were on this computer.
paths="--remap-path-prefix=$HOME=~ --remap-path-prefix=$(cd .. && pwd)=."
export RUSTFLAGS="${SYSROOT:+--sysroot $SYSROOT} $paths -C linker=wasm-ld -C target-feature=+simd128,+bulk-memory --cfg getrandom_backend=\"custom\""
cargo build --release --target wasm32-unknown-unknown
built=../project-data/target/wasm32-unknown-unknown/release/bunny_blast_web.wasm
wasm-opt -O4 --enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals --enable-reference-types --enable-multivalue $built -o ../project-data/build/nes.wasm
