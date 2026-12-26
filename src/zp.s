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
eyev:     .res 1        ; eye << 3, for wall texture rows
fxp:      .res 1        ; fraction toward +x, and toward -x
fxm:      .res 1
fyp:      .res 1
fym:      .res 1
home:     .res 1        ; sector under the camera
combo0:   .res 1        ; floor tile set for this view angle, before the column's side
; column
col:      .res 1
colx:     .res 1        ; col + 32, for attributes
thbank:   .res 1
sidec:    .res 1        ; side class the banks below are set for
m:        .res 2        ; what the ray gains across for a cell along; also points into tables by it
lx:       .res 1
ly:       .res 1
lu:       .res 1        ; log direction along the floor pattern's axes
lv:       .res 1
kx:       .res 1
ky:       .res 1
chrc:     .res 1
fmat:     .res 1        ; the flat being drawn: palette in bits 7-6, pattern in bit 4
fbank:    .res 1
tbank:    .res 1
uvbank:   .res 1
uflip:    .res 1
cur:      .res 1
new:      .res 1
my:       .res 1
acc:      .res 1
; face being crossed
s:        .res 1
la:       .res 1        ; lx or ly, whichever the face uses
lh:       .res 1        ; log height of the flat being drawn
uu:       .res 1
umode:    .res 1        ; nonzero: uu not worked out yet
wtile:    .res 1
; cut cells and their slanted lines
octn:     .res 1        ; ray octant * 2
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
; edges waiting for their far side. pf: set number, negative when there is none
bpf:      .res 1
bpal:     .res 1
blo:      .res 1
bstep:    .res 1
tpf:      .res 1
tpal:     .res 1
thi:      .res 1
tstep:    .res 1
; the surface being filled
spal:     .res 1
ny:       .res 1
stepy:    .res 1        ; far edge of a riser or lintel
; edge drawing
echr:     .res 1
estep:    .res 1
fpalc:    .res 1
idx:      .res 1
lim:      .res 1
savend:   .res 1
ra:       .res 1
; fills
exv:      .res 1
veye:     .res 1
ku:       .res 1
kv:       .res 1
fbase:    .res 1        ; height class the pointers below are set for
cbase:    .res 1
kp0:      .res 2
kp1:      .res 2
kp2:      .res 2
ep:       .res 2
rp:       .res 2
sp_:      .res 2
tp:       .res 2
jv:       .res 2
fpf:      .res PATTERN_ROWS*2
fpc:      .res PATTERN_ROWS*2
ur:       .res PATTERN_ROWS*2
vr:       .res PATTERN_ROWS*2
p_oct:    .res 2
p_m:      .res 2
p_lx:     .res 2
p_ly:     .res 2
p_kx:     .res 2
p_ky:     .res 2
p_lu:     .res 2
p_lv:     .res 2
; frame hand-off
wb:       .res 1        ; WRAM bank being drawn into
upbank:   .res 1
upshown:  .res 1        ; WRAM bank of the picture on screen
ready:    .res 1
cbank:    .res 1        ; what $C000 shows, for the interrupt to restore
irqstep:  .res 1
vcount:   .res 1
ticks:    .res 1        ; since the last picture went up: 3 a video frame, at 95, 208 and 241
odd:      .res 1
quota:    .res 1
lastup:   .res 1
pad:      .res 1
padold:   .res 1
frozen:   .res 1        ; set by the test scripts: no title, nothing moves
topwin:   .res 1        ; CHR window at the top of the screen

.bss
fh:       .res 64
ch:       .res 64
fpal:     .res 64
cpal:     .res 64
rpat:     .res 64
rpal:     .res 64
fid:      .res 64       ; same number: same floor, no boundary between them
cid:      .res 64
lf:       .res 48       ; log height of the eye above each floor, 0 = not below the eye
lc:       .res 48
lxp:      .res 24       ; scale at each gridline, by direction
lxm:      .res 24
lyp:      .res 24
lym:      .res 24
nsec:     .res 1
frames:   .res 2
