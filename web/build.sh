#!/bin/sh
# Builds the play page's NES. SYSROOT: a Rust sysroot with the wasm32-unknown-unknown library.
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
export RUSTFLAGS="${SYSROOT:+--sysroot $SYSROOT} -C linker=wasm-ld -C target-feature=+simd128,+bulk-memory --cfg getrandom_backend=\"custom\""
cargo build --release --target wasm32-unknown-unknown
