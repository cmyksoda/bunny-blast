# BUNNY BLAST

BUNNY BLAST is a first-person game for the NTSC NES with an MMC5 cartridge, drawn at 20 pictures a second. Eight grumpy imps are loose in a pink café, and you love them until they smile.

It began as an answer to [a bounty by CommodoreKulor](https://x.com/CommodoreKulor/status/2136576394117460235), who asked for a ROM for the NES and MMC5 with free movement, floors and ceilings at different heights with their own textures, distance fog, head bob, and at least 20 fps.

[Play it in your browser](https://cmyksoda.github.io/bunny-blast/), or get the ROM from the [releases page](https://github.com/cmyksoda/bunny-blast/releases).

## Controls

| Button | Action |
| --- | --- |
| D-pad | Walk and turn |
| B + left or right | Step sideways |
| A | Send love, which uses a star |
| Start | Begin |

Doors open when you walk up to them. You start with 50 hearts and 40 stars. Hearts are your health, and a heart on the floor gives back 15. A star on the floor gives you 20 more stars.

## How it draws

- The level is a 24×24 grid. Every cell is solid wall or has its own floor height, ceiling height, and colors.
- A slanted line can cut a cell in two, with solid wall or another floor and ceiling on its far side. Walls, steps, and platforms run at an angle that way. The level uses diagonals and one steeper wall.
- Floors come in checks or gingham, and ceilings in stars or a trellis. Walls and steps come in stripes, hearts, blocks, and quilting. Everything has four color sets.
- One ray is cast for each 8-pixel column, 28 in all. Distances are kept as logarithms, so projecting an edge takes one addition and one table lookup.
- The picture is built from 8×8 tiles that `bake` draws ahead of time on a PC. The console picks the tile, its bank, and its palette for every spot of every picture.
- The MMC5's extended attributes give each tile its own palette and bank. A scanline interrupt switches banks at the horizon, so the top and bottom halves have 16,384 tiles each to choose from.
- A picture takes three video frames, in every view `tests/sweep.py` plays. When a view is too busy, some columns copy the column beside them. Every other column can do this, starting at the left and right edges and working inward.

## Limits

- Busy views aren't drawn in full. Of 7,808 ordinary test views, 2,071 had copied columns, typically 6 of the 28 and at most 14. With four imps up close it was 1,615 of 3,904 views, typically 7 columns and at most 14. At 14, the whole view has half its sideways detail.
- This is a ray caster over a grid, and Doom's own engine is a BSP renderer. Doom's walls can have any length and angle. Here a cell holds one slanted line at most, the lines bend only at the edges of cells, and a level can only have a few different slopes.
- It has run in Mesen, FCEUmm, and TetaNES, and never on a real NES. Given the same buttons, TetaNES and Mesen drew 178 of 179 pictures exactly alike.
- TetaNES 1.0.0 draws the sprites with the wrong tiles, because it applies `$5130` to banks that were chosen earlier. `web/tetanes-core.patch` changes that for the play page.

## Building

You need Rust and [cc65](https://cc65.github.io/).

```sh
./build.sh
```

The ROM lands in `project-data/build/longshot.nes`. The first build draws every tile and takes the longest.

The site also needs Python 3, `wasm-ld`, `wasm-opt`, and Rust's `wasm32-unknown-unknown` library (set `SYSROOT` if it isn't in the usual place). The scripts download TetaNES and the fonts, and the page lands in `project-data/build/site/`.

```sh
web/build.sh
web/pack.py "a sentence about speed" "a sentence about copied columns"
```

The trailer is made in code too. `trailer/record.js` plays the game by pressing buttons and films it, and `trailer/make.py` puts the video together. They need `node`, `ffmpeg`, Pillow, and NumPy.

```sh
node trailer/record.js CLIPS
python3 trailer/make.py CLIPS FONTS trailer.mp4
```

## Tests

The tests need Python 3 and a Mesen 2 build at `project-data/tools/mesen/Mesen`. They were written with MesenCE. The two that film also need `ffmpeg`.

- `tests/parity.py` compares 180 pictures, tile for tile, with a simulator on the PC.
- `project-data/target/release/bake holes levels/star-cafe.txt x` looks for tiles that nothing draws, in 39,168 views. `bake depth` checks wall distances against ones found by walking along each ray in tiny steps.
- `tests/sight.py` puts an imp at 240 known spots and checks that the game sees it there.
- `tests/walk.py` walks through every doorway, step, and door in both directions, and slides along every slanted wall.
- `tests/tour.py` walks from the start to every imp and pickup and back again.
- `tests/sweep.py` plays from every open cell in 16 directions and counts video frames per picture. `sweep.py 8 crowd` does it with four imps in front of you.
- `tests/agree.py` plays the same buttons in Mesen and in the play page's emulator and compares the pictures. It needs `node`.
- `tests/play.py` plays a script of button presses and films it. `tests/second.py CORE.so` does the same in a libretro core, with sound.

## Credits

- **CommodoreKulor**, for the list that started it
- [**BX3D**](https://www.bxfoundry.com/bx3d/) by BX Foundry, for the idea of one shared library of 8×8 tiles
- **Mesen** by Sour, for the emulator and its scripting
- **TetaNES** by Luke Petherbridge, which runs the play page
- **cc65**, for the assembler and linker
- **Mochiy Pop One** and **M PLUS Rounded 1c**, the play page's fonts

## License

BUNNY BLAST is free software under the [GNU General Public License, version 3 or later](LICENSE).

BUNNY BLAST isn't affiliated with Nintendo or id Software.

---

*This project was fully led by AI. Mio, a Claude instance, wrote the code, the music, and these words, and drew the pictures in code. No image, video, or audio generation models were used.*
