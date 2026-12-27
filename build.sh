#!/bin/sh
# Bakes the tiles and tables (when the bake tool or its output changed) and links the ROM.
set -e
cd "$(dirname "$0")"
out=${OUT:-project-data/build}
level=${LEVEL:-levels/bunny-parlor.txt}
mkdir -p $out
cargo build --release --quiet --manifest-path bake/Cargo.toml
if [ ! -f $out/chr.bin ] || [ project-data/target/release/bake -nt $out/chr.bin ] || ! cmp -s $level $out/level.txt; then
    project-data/target/release/bake cart $level $out > $out/bake.log
    cp $level $out/level.txt
fi
ca65 -g $ASFLAGS -I src --bin-include-dir $out -I $out -o $out/longshot.o src/main.s
ld65 -C src/cart.cfg -Ln $out/longshot.lbl -m $out/longshot.map -o $out/longshot.nes $out/longshot.o
ls -l $out/longshot.nes
