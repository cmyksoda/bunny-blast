; Zero page and RAM.

.zeropage
t0:       .res 1
t1:       .res 1
t2:       .res 1
; camera
px:       .res 2        ; 8.8 cells
py:       .res 2
theta:    .res 1
eye:      .res 1
fxp:      .res 1        ; fraction toward +x, and toward -x
fxm:      .res 1
fyp:      .res 1
fym:      .res 1
home:     .res 1        ; sector under the camera
camq:     .res 2        ; the camera's place in the floor pattern along v, and counted backward
fbank:    .res 1        ; code and tables of this view angle's floors, and ceilings
tbank:    .res 1
; column
col:      .res 1
colx:     .res 1        ; col + 32, for attributes
thbank:   .res 1
m:        .res 2        ; what the ray gains across for a cell along; also points into tables by it
lx:       .res 1
ly:       .res 1
lu:       .res 1        ; log direction along the floor pattern's axes
lv:       .res 1
kx:       .res 1        ; slope classes of both kinds of faces
ky:       .res 1
vbank:    .res 1        ; the floor's states for that way
uflip:    .res 1
cur:      .res 1
new:      .res 1
my:       .res 1
acc:      .res 1        ; what is left of the cell across the ray's main axis
; face being crossed
s:        .res 1
la:       .res 1        ; lx or ly, whichever the face uses
kface:    .res 1        ; kx or ky, the same way
kp:       .res 2        ; its rises by screen y / 4
edist:    .res 1        ; distance class of lines here
lh:       .res 1        ; log height of the flat being drawn
uu:       .res 1
umode:    .res 1        ; 1: across the ray's lesser axis, $80: slanted
wtile:    .res 1
; cut cells and their slanted lines
octv:     .res 1        ; ray octant, bit 7: the floor pattern's v runs backward
octn:     .res 1        ; the octant * 2
raycode:  .res 2        ; its code
homec:    .res 1        ; the camera's cell, bit 7 set, if it is cut
cut:      .res 1
into:     .res 1        ; sector past the line, negative when the ray misses it
along:    .res 1
fmaj:     .res 1        ; how far along its cell the camera is, the way the ray goes
nmaj:     .res 1        ; gridlines crossed on the ray's main axis
cutdir:   .res 1        ; normal of the line `resolve` looked at last
atx:      .res 1        ; a point in a cell
aty:      .res 1
lie:      .res 2
sides:    .res 2
here:     .res 1        ; places of its two sectors in the tables: this one and CUT apart
near:     .res 2
past:     .res 2
pull:     .res 1        ; how the ray's slope and the line's work together
; open span: rows toprow..botend-1, as compose buffer pages
boty:     .res 1
topy:     .res 1
botend:   .res 1
toprow:   .res 1
; Lines waiting for their far side, one from below and one from above: the page with their tiles, what
; to add to a row's place in it, the set they are from, the palette of their near side, and their first
; row or the one after their last
bline:    .res 2
bplace:   .res 1
bset:     .res 1
bpal:     .res 1
blo:      .res 1
tline:    .res 2
tplace:   .res 1
tset:     .res 1
tpal:     .res 1
tend:     .res 1
; the surface or line being drawn
spal:     .res 1
ny:       .res 1
stepy:    .res 1        ; far edge of a step or lintel
idx:      .res 1
lim:      .res 1
rfrom:    .res 1        ; rows to fill
rend:     .res 1
rto:      .res 1
tlow:     .res 2        ; tp for rows below the horizon
exv:      .res 1
skyline:  .res 2        ; what to add to `skyturn` for the sky's place, by column
skyturn:  .res 1
; the wall being drawn
wpal:     .res 1
tile:     .res 1
; what columns of the same wall share
again:    .res 1        ; bit 7 clear: this column shows the wall of the one two back
wcol:     .res 1        ; last column that did
wcell:    .res 1        ; where it was hit in the map
wlog:     .res 1        ; log of its distance
wnew:     .res 1
wcur:     .res 1
woct:     .res 1
wmode:    .res 1
wfull:    .res 1        ; FULL: walls around here come from the tables, these ones
wdp:      .res 2
wturn:    .res 1        ; for a slanted one, how the view is turned to it
wstyle:   .res 1
wfloor:   .res 1        ; palettes beside it, the way the tables keep them
wceil:    .res 1
wown:     .res 1        ; and its own
wabove:   .res 1        ; what its upper half has beside it, and its lower one
wbelow:   .res 1
; Turns palettes back, and into others for walls in other colors than their design's
wtint:    .res 1
flip:     .res 1        ; the same, and picks the mirrored tiles
place     = t2          ; where along its cell, from the side it is kept from
wdist:    .res 1
wgrade:   .res 1
wseen:    .res 2        ; its base and molding: bit 7 once these are known, and what to add to a
wplaces:  .res 2        ; height for places and rows
wfirst:   .res 2
wlast:    .res 2
fmin:     .res 1        ; how far into its cell the camera is on the ray's lesser axis
wlines:   .res 1        ; gridlines between the first one and this wall's
waxis:    .res 1        ; 0: it is across x, else y
; floors and ceilings
ku:       .res 1        ; log distance along both axes, before the row's share
kv:       .res 1
fvar:     .res 1        ; their ninth bits, for rows that test for their end
fplace:   .res 1        ; height class and column
flast:    .res 1        ; rows from the horizon
cflip:    .res 1        ; turns the floor's palette into the ceiling's
pu:       .res 2        ; states along u and v, with the camera's place in the low byte
pw:       .res 2
rp:       .res 2
sp_:      .res 2
jv:       .res 2
slo:      .res 2        ; where a shape's data is, by distance; fixed low bytes
shi:      .res 2
sbank:    .res 2
shape:    .res 2        ; its data, the tiles of one place, and their palettes and banks
tp:       .res 2
ap:       .res 2
p_oct:    .res 2
p_m:      .res 2
p_lx:     .res 2
p_ly:     .res 2
mixed:    .res 1        ; nonzero: a floor or ceiling of another height was in the way
mixhome:  .res 1        ; and what it is before any was
lowest:   .res 1        ; toprow, or the first row below the horizon if that is lower
          .res 1
p_lu:     .res 2
p_lv:     .res 2
; frame hand-off
wb:       .res 1        ; WRAM bank being drawn into
upbank:   .res 1
upshown:  .res 1        ; WRAM bank of the picture on screen
ready:    .res 1
cbank:    .res 1        ; what $C000 shows, for the interrupt to restore
irqstep:  .res 1        ; splits passed on this video frame
vcount:   .res 1
ticks:    .res 1        ; since the last picture went up: 5 a video frame
left:     .res 1        ; columns still to draw
nflat:    .res 1        ; how many of those can wait
odd:      .res 1
lastup:   .res 1
pad:      .res 1
padold:   .res 1
savend:   .res 1        ; a thing's number while it is drawn
frozen:   .res 1        ; set by the test scripts: no title, nothing moves
topwin:   .res 1        ; CHR window at the top of the screen

.bss
fh:       .res 64
ch:       .res 64
fpal:     .res 64
cpal:     .res 64
rpat:     .res 64       ; style of a wall, or for an open sector, bit 7: water
rpal:     .res 64
fid:      .res 64       ; same number: same floor, no boundary between them
cid:      .res 64
nowfid:   .res 48       ; `fid`, or $80 for a shut door
lf:       .res 48       ; log height of the eye above each floor, 0 = not below the eye
lc:       .res 48
full:     .res 48       ; FULL or ROOFED
lxp:      .res 24       ; scale at each gridline, by direction
lxm:      .res 24
lyp:      .res 24
lym:      .res 24
fflat:    .res 48       ; palette of a floor, and TWIN if it is water
lines:    .res 5        ; where they are
counting: .res 1        ; nonzero: the MMC5 went on counting lines while the screen was off
leanlo:   .res 2        ; `wdp` of walls along the map's axes
leanhi:   .res 2
rushed:   .res 1        ; 1: there isn't time for a ray in every odd column
shift:    .res 1        ; lines the view is scrolled by, 0 to 4
shown:    .res 1        ; its first line in the tile map
bobbed:   .res 1        ; the scroll of the next picture
floortop: .res 32       ; first row of the nearest floor by column, and its sector
floorcur: .res 32
; Odd columns that wait, and from its end back, far ones that wait even longer
flats:    .res 16
nfar:     .res 1        ; place for the next one of those
done:     .res 32       ; nonzero: this odd column is drawn already
exact:    .res 32       ; nonzero: nothing borrowed in this column
pose:     .res 6        ; camera of the last picture: px to eye
posed:    .res 1        ; nonzero while nothing else in view has moved since
nsec:     .res 1
frames:   .res 2

; For the sprites, by column and in the same bank as the picture: scale of the nearest step or arch,
; 0 if there is none, and the first and last line that show anything beyond it. Then the same for
; the farthest one.
VEIL     = $6240
VEIL_TOP = VEIL + 32
VEIL_END = VEIL + 64
FAR_VEIL = VEIL + 96
