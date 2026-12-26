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
; floor pattern frame
pu:       .res 1
pvs:      .res 1        ; v position, nibbles swapped
qa:       .res 1        ; which of lx/ly drives u
qb:       .res 1
fbank0:   .res 1
cbank0:   .res 1
chr0:     .res 1
; column
col:      .res 1
m:        .res 1
lx:       .res 1        ; lx and ly stay adjacent: indexed by qa/qb
ly:       .res 1
kx:       .res 1
ky:       .res 1
rx:       .res 1
ry:       .res 1
uflip:    .res 1
cur:      .res 1
new:      .res 1
my:       .res 1
acc:      .res 1
; face being crossed
s:        .res 1
rr:       .res 1
uu:       .res 1
umode:    .res 1        ; nonzero: uu not worked out yet
wready:   .res 1
wtex:     .res 1        ; nonzero: textured, zero: wtile everywhere
wtile:    .res 1
wbk:      .res 1
wsb:      .res 1
wex:      .res 1
; open span: rows toprow..botend-1
boty:     .res 1
topy:     .res 1
botend:   .res 1
toprow:   .res 1
; waiting edges
botp:     .res 1
bk:       .res 1
bpal:     .res 1
by:       .res 1
blo:      .res 1
bstep:    .res 1
bfog:     .res 1
topp:     .res 1
tk:       .res 1
tpal:     .res 1
ty_:      .res 1
thi:      .res 1
tstep:    .res 1
tfog:     .res 1
; the surface being filled
skind:    .res 1        ; 0 flat, 1 wall
spal:     .res 1
nlo:      .res 1
nhi:      .res 1
nstep:    .res 1
ny:       .res 1
; edge drawing
epf:      .res 1
ey:       .res 1
estep:    .res 1
ea:       .res 1
eb:       .res 1
idx:      .res 1
lim:      .res 1
ra:       .res 1
rb:       .res 1
; fills
exv:      .res 1
veye:     .res 1
ku:       .res 1
kv:       .res 1
fbase:    .res 1
cbase:    .res 1
kp0:      .res 2
kp1:      .res 2
kp2:      .res 2
ep:       .res 2
rp:       .res 2
rq:       .res 2
sp_:      .res 2
tp:       .res 2
pg:       .res 2
jv:       .res 2
fpf:      .res 16
fpc:      .res 16
p_oct:    .res 2
p_m:      .res 2
p_lx:     .res 2
p_ly:     .res 2
p_kx:     .res 2
p_ky:     .res 2
p_rx:     .res 2
p_ry:     .res 2
; frame hand-off
wb:       .res 1        ; WRAM bank being drawn into
upbank:   .res 1
ready:    .res 1
cbank:    .res 1        ; what $C000 shows, for the interrupt to restore
irqstep:  .res 1
vcount:   .res 1
lastup:   .res 1
pad:      .res 1
padold:   .res 1

.bss
fh:       .res 64
ch:       .res 64
fpal:     .res 64
cpal:     .res 64
rpat:     .res 64
rpal:     .res 64
lf:       .res 48       ; log height of the eye above each floor, 0 = not below the eye
lc:       .res 48
lxp:      .res 24       ; scale at each gridline, by direction
lxm:      .res 24
lyp:      .res 24
lym:      .res 24
nsec:     .res 1
frames:   .res 2
