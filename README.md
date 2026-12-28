# BUNNY BLAST

BUNNY BLAST is a first-person game for the NTSC NES with an MMC5 cartridge, drawn at 20 pictures a second. Ten grumpy imps are loose in a candy castle, and you love them until they smile. The castle has a courtyard under the sky, a moat, stairwells, a tunnel, and a ledge high above a hall of pillars.

It began as an answer to [a bounty by CommodoreKulor](https://x.com/CommodoreKulor/status/2136576394117460235), who asked for a ROM for the NES and MMC5 with free movement, floors and ceilings at different heights with their own textures, distance fog, head bob, and at least 20 fps.

[Play it in your browser](https://cmyksoda.github.io/bunny-blast/) ([version 1](https://cmyksoda.github.io/bunny-blast/v1/) and [version 2](https://cmyksoda.github.io/bunny-blast/v2/) are there too), or get the ROM from the [releases page](https://github.com/cmyksoda/bunny-blast/releases).

## Controls

| Button | Action |
| --- | --- |
| D-pad | Walk and turn |
| B + left or right | Step sideways |
| A | Send love, which uses a star |
| Start | Begin |

Doors open when you walk up to them. You can climb steps up to 24 units tall and drop from any height. You start with 50 hearts and 40 stars. Hearts are your health, and a heart on the floor gives back 15. A star on the floor gives you 20 more stars.

## How it draws

- The level is a 24×24 grid. Every cell is solid wall or has its own floor height, ceiling height, and colors. The castle's floors lie at five heights from 8 to 96, and your eyes are 48 above the one you stand on.
- A slanted line can cut a cell in two, with solid wall or another floor and ceiling on its far side. The castle has six of them.
- A ceiling can be open sky. The clouds drift past as you turn.
- One ray is cast for each 8-pixel column, 28 in all. Distances are kept as logarithms, so projecting an edge takes one addition and one table lookup.
- The picture is built from 8×8 tiles that `bake` draws ahead of time on a PC. The console picks the tile, its bank, and its palette for every spot of every picture.
- Walls in the castle's flat hall have bunny portraits or ice cream windows on them. The cartridge holds 774 ways such a wall can cross a column, by slope and distance, each with up to 80 places along the wall. The console looks up the nearest one and copies the whole column of tiles.
- Those pictures are made for one eye height, so walls near stairs, ledges, and open sky wear candy stripes instead. Stripes look the same from any height, and one tile fills a column of any length.
- Every column remembers its nearest and farthest ledge or arch, which is how an imp can peek over one.
- Floors are tiled, ceilings have lamps, and the water has a net of light on it. The haze is a dither in the tiles themselves. It starts 3.5 cells away and covers everything past 11.
- The MMC5's extended attributes give each tile its own palette and bank. A scanline interrupt switches banks at the horizon, so the top and bottom halves have 16,384 tiles each to choose from.
- A picture takes three video frames. When a view is too busy for that, some columns copy the column beside them.

## Limits

- The timing test looks in 8 directions from 541 spots. All of those 4,328 views were on time. In 474 of them some columns copied the one beside them, typically 5 of the 28 and at most 14.
- With four imps right in front of you, 4,324 of the 4,328 views were on time, and the others took four video frames instead of three. Copied columns showed up in 1,167 of the 4,328, typically 7.
- Walls farther than 6.5 cells away have no pictures, because the haze would only turn them into speckles.
- Small steps cost the most to draw, since you see their tops. A drop taller than you are costs less, because only its edge shows.
- Sprites are hidden by whole 8×16 tiles, so an imp's feet can stick out up to half a tile past a ledge.
- This is a ray caster over a grid, and Doom's own engine is a BSP renderer. Doom's walls can have any length and angle. Here a cell holds one slanted line at most, the lines bend only at the edges of cells, and a level can only have a few different slopes.
- It has run in Mesen, FCEUmm, Nestopia, and TetaNES, and never on a real NES. Given the same buttons, TetaNES and Mesen drew 178 of 179 pictures exactly alike.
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

The side-by-side video about version 2 is made in code too. It plays that version's level, so build the ROM with `LEVEL=levels/bunny-parlor.txt ./build.sh` first. `trailer/record.js` plays the game by pressing buttons and films it, and `trailer/compare.py` puts the video together with one you give it. They need `node`, `ffmpeg`, Pillow, and NumPy. The trailer for version 1 is made by the code of its own tag.

```sh
node trailer/record.js CLIPS
python3 trailer/compare.py CLIPS FONTS side-by-side.mp4 THEIR-VIDEO.mp4
```

## Tests

The tests need Python 3 and a Mesen 2 build at `project-data/tools/mesen/Mesen`. They were written with MesenCE. The two that film also need `ffmpeg`.

- `tests/parity.py` compares 180 pictures, tile for tile, with a simulator on the PC.
- `project-data/target/release/bake holes levels/bunny-castle.txt` looks for tiles that nothing draws, in 43,072 views, and for pictures seen from a wrong height. `bake depth` checks wall distances against ones found by walking along each ray in tiny steps.
- `tests/sight.py` puts an imp at 360 known spots and checks that the game sees it there.
- `tests/ledges.py` puts an imp in 600 random spots and checks which of its tiles show past ledges, arches, and walls.
- `tests/walk.py` walks through every doorway, step, and door in both directions, tries to climb every ledge that is too tall, and slides along every slanted wall.
- `tests/tour.py` walks from the start to every imp and pickup and back again.
- `tests/sweep.py` plays from every open cell in 16 directions, in four emulators at once, and counts video frames per picture. `sweep.py 8` uses 8 directions, and `sweep.py 8 crowd` puts four imps in front of you.
- `tests/agree.py` plays the same buttons in Mesen and in the play page's emulator and compares the pictures. It needs `node`.
- `tests/play.py` plays a script of button presses and films it. `tests/second.py CORE.so` does the same in a libretro core, with sound, and counts frames that show a picture in another way than the frame before.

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
