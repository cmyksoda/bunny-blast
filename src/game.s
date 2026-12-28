; Everything that isn't drawing the view: the title, walking, doors, imps, pickups, sprites.

BTN_A      = $80
BTN_B      = $40
BTN_START  = $10
BTN_UP     = $08
BTN_DOWN   = $04
BTN_LEFT   = $02
BTN_RIGHT  = $01

EYE_HEIGHT = STRIP_EYE
GRAVITY    = 5
STEP_UP    = 24                 ; tallest step that can be walked
HEADROOM   = 50
REACH      = 40                 ; how much higher or lower others can be and still touch the player
RADIUS     = 80                 ; how close the camera gets to a wall, 1/256 cells
WALK       = 48                 ; top speed, 1/256 cells a picture
NUDGE      = 3                  ; how far a slanted wall pushes back, so sliding never sticks
TURN       = 6

OAM        = $7F00              ; sprites travel with their picture, one page in each WRAM bank

IMP        = 1
HEART      = 2
STAR       = 3
; imp states
ASLEEP     = 0
GRUMPY     = 1
HAPPY      = 2                  ; counting down to leaving
CLOSE      = 9                  ; cells

.zeropage
fspd:     .res 1                ; forward and sideways speed, signed
sspd:     .res 1
turnv:    .res 1
movex:    .res 2
movey:    .res 2
relx:     .res 2
rely:     .res 2
tryx:     .res 2
tryy:     .res 2
wasx:     .res 2                ; where the player stood before this step
wasy:     .res 2
touched:  .res 1                ; the place tried last was in a cut cell
stopped:  .res 1                ; one of those was in the way,
stopdir:  .res 1                ; and this is its line's normal
nudge:    .res 1
glide:    .res 1                ; distance to go along the line
ahead:    .res 1
oami:     .res 1
sprx:     .res 1
sprbot:   .res 1
sprcol:   .res 1
sprrow:   .res 1
sprpat:   .res 1
sprattr:  .res 1
sprs:     .res 1
sprscale: .res 1
nfound:   .res 1
found_at: .res 1
thing:    .res 1
sinm:     .res 1                ; the view direction as sizes and signs
sins:     .res 1
cosm:     .res 1
coss:     .res 1
dxs:      .res 1                ; signs of a thing's offset
dys:      .res 1
sideways: .res 1
cellp:    .res 2

.bss
dtop:     .res 64               ; doors: open height, 0 = not a door
kind:     .res THINGS
xlo:      .res THINGS
xhi:      .res THINGS
ylo:      .res THINGS
yhi:      .res THINGS
state:    .res THINGS
timer:    .res THINGS
love:     .res THINGS           ; hits an imp still needs
seen:     .res THINGS           ; was in view last picture
close:    .res THINGS           ; near enough to matter
sprys:    .res 3                ; where the rows of a sprite are
sprlast:  .res 1
beat:     .res 1                ; counts pictures,
round:    .res 1                ; and the things whose distance was checked last
FOUND_MAX  = 8
found:    .res FOUND_MAX        ; things in view: number, scale, screen column
fscale:   .res FOUND_MAX
fcol:     .res FOUND_MAX
oamend:   .res 2                ; sprite bytes in use, by WRAM bank
dstate:   .res 48               ; doors: 0 shut, 1 lifting, 2 open, 3 lowering
dtimer:   .res 48
pfloor:   .res 1                ; floor the player stands on
eyebase:  .res 1                ; eye before the bob
falling:  .res 1                ; how far it falls with every picture
bobt:     .res 1
hearts:   .res 1
stars:    .res 1
grumpy:   .res 1                ; imps left to love
target:   .res 1
firet:    .res 1
ouch:     .res 1
yay:      .res 1
over:     .res 1                ; 0 playing, 1 won, 2 out of hearts
overt:    .res 1
padnew:   .res 1
zbuf:     .res 32               ; scale of the wall that ends each column
hudtop:   .res 8                ; status bar: hearts then stars, three rows of tiles
hudmid:   .res 8
hudlow:   .res 8
hudface:  .res 16
hudgo:    .res 1
hudlast:  .res 1
mood:     .res 1

.segment "GAME"
    .include "game.inc"
    .include "text.inc"

; ---------------------------------------------------------------- screens

; Copies a whole screen (A = page of `screens` at $A000) while the picture is off.
show_screen:
    sta cellp+1
    lda #0
    sta cellp
    lda #SCREENS_BANK
    sta $5115
    bit $2002
    lda #$20
    sta $2006
    lda #0
    sta $2006
    tay
    ldx #4
@nt:
    lda (cellp),y
    sta $2007
    iny
    bne @nt
    inc cellp+1
    dex
    bne @nt
    lda #2
    sta $5104
    ldx #$5C
@page:
    stx t2
    lda cellp+1
    pha
    ldy #0
@at:
    pla
    pha
    sta cellp+1
    lda (cellp),y
    ldx t2
    stx cellp+1
    sta (cellp),y
    iny
    bne @at
    pla
    tax
    inx
    stx cellp+1
    ldx t2
    inx
    cpx #$60
    bne @page
    lda #1
    sta $5104
    rts

; A/X = palette table for the background; sprites always use theirs.
palettes:
    sta cellp
    stx cellp+1
    bit $2002
    lda #$3F
    sta $2006
    ldy #0
    sty $2006
@bg:
    lda (cellp),y
    sta $2007
    iny
    cpy #16
    bne @bg
    ldy #0
@sp:
    lda sprpal,y
    sta $2007
    iny
    cpy #16
    bne @sp
    rts

screen_off:
    lda #PPUCTRL_OFF
    sta $2000
    lda #0
    sta $5204
    bit $2002
:   bit $2002
    bpl :-
    lda #0
    sta $2001
    rts

title_loop:
    jsr screen_off
    lda #$A8
    jsr show_screen
    lda #<titlepal
    ldx #>titlepal
    jsr palettes
    jsr hide_sprites
    lda #C_TITLE / 64
    sta $5130
    sta topwin
    lda #SONG_TITLE
    sta songreq
    bit $2002
:   bit $2002
    bpl :-
    lda #0
    sta $2005
    sta $2005
    lda #%00001010
    sta $2001
    lda #PPUCTRL_ON
    sta $2000
@wait:
    lda vcount
:   cmp vcount
    beq :-
    jsr read_pad
    lda padnew
    and #BTN_START | BTN_A
    beq @wait
    lda #SFX_START
    sta sfxreq
    ldx #30
@pause:
    lda vcount
:   cmp vcount
    beq :-
    dex
    bne @pause
    jsr screen_off
    rts

hide_sprites:
    ldy #1                      ; both pictures' pages
@page:
    sty $5113
    ldx #0
    lda #$F8
@one:
    sta OAM,x
    inx
    inx
    inx
    inx
    bne @one
    dey
    bpl @page
    stx $2003
    stx oamend
    stx oamend+1
    lda #>OAM
    sta $4014
    rts

; The last word: a picture frame with a big bunny and some text, until Start.
ending:
    jsr screen_off
    lda #$A0
    jsr show_screen
    lda #<bgpal
    ldx #>bgpal
    jsr palettes
    jsr hide_sprites
    lda #<text_won
    ldx #>text_won
    ldy over
    dey
    beq :+
    lda #<text_lost
    ldx #>text_lost
:   sta cellp
    stx cellp+1
    ldy #0
@line:
    lda (cellp),y
    beq @face
    sta $2006
    iny
    lda (cellp),y
    sta $2006
    iny
    lda (cellp),y
    tax
    iny
:   lda (cellp),y
    sta $2007
    iny
    dex
    bne :-
    beq @line
@face:
    ldx #FACES+16               ; happy, or sad
    ldy over
    dey
    beq :+
    ldx #FACES+48
:   ldy #0
@row:
    lda #>($2000 + 9*32)        ; rows 9 to 12, columns 14 to 17
    sta $2006
    tya
    asl
    asl
    asl
    asl
    asl
    adc #<($2000 + 9*32 + 14)
    sta $2006
    .repeat 4
    stx $2007
    inx
    .endrepeat
    iny
    cpy #4
    bne @row
    .repeat 3, r                ; the screen comes with zeros: put the real numbers there
    HUD_RUN 23+r, 5, hudtop + r*8, 4
    HUD_RUN 23+r, 24, hudtop + r*8 + 4, 4
    .endrepeat
    lda #0
    sta topwin
    sta $5130
    sta $2005
    sta $2005
    lda #SONG_TITLE
    sta songreq
    bit $2002
:   bit $2002
    bpl :-
    lda #%00001010
    sta $2001
    lda #PPUCTRL_ON
    sta $2000
@wait:
    lda vcount
:   cmp vcount
    beq :-
    jsr read_pad
    lda padnew
    and #BTN_START
    beq @wait
    jmp start_over

; ---------------------------------------------------------------- starting a level

new_game:
    jsr load_level
    lda #$A0
    jsr show_screen
    lda #<bgpal
    ldx #>bgpal
    jsr palettes
    jsr hide_sprites
    lda #$FF
    sta zbuf+COL_LAST+1         ; nothing beside the last column
    lda #50
    sta hearts
    lda #40
    sta stars
    lda #0
    sta fspd
    sta sspd
    sta turnv
    sta bobt
    sta posed
    sta firet
    sta ouch
    sta yay
    sta over
    sta grumpy
    sta ready
    sta padold
    lda #$FF
    sta target
    sta hudlast
    ldx #THINGS-1
@thing:
    lda #0
    sta state,x
    sta timer,x
    sta seen,x
    lda #2
    sta love,x
    lda kind,x
    sta close,x
    cmp #IMP
    bne :+
    inc grumpy
:   dex
    bpl @thing
    lda #0
    sta round
    sta falling
    jsr floor_here
    lda fh,y
    sta pfloor
    clc
    adc #EYE_HEIGHT
    sta eyebase
    sta eye
    lda #SONG_LEVEL
    sta songreq
    rts

LV      = $A000                 ; the level, in its own bank
LV_COLS = LV + 1152
LV_REST = LV_COLS + 10*64

load_level:
    lda #LEVEL_BANK
    sta $5115
    lda #0
    jsr copy_bank
    lda #1
    jsr copy_bank
    ldx #0
@cols:
    lda LV_COLS,x
    sta fh,x
    lda LV_COLS+256,x
    sta fh+256,x
    inx
    bne @cols
    ldx #63
@doors:
    lda LV_COLS+512,x
    sta dtop,x
    dex
    bpl @doors
    ldx #47
    lda #0
@shut:
    sta dstate,x
    dex
    bpl @shut
    lda LV_REST
    sta nsec
    ldx #4
@start:
    lda LV_REST+1,x
    sta px,x                    ; px, py and theta are laid out like the level's start
    dex
    bpl @start
    ldx #THINGS*5-1
@things:
    lda LV_REST+6,x
    sta kind,x
    dex
    bpl @things
    lda #0
    sta wb
    sta $5113
    rts

; Maps and ray code go into both WRAM banks, since either may be on show while drawing.
copy_bank:
    sta $5113
    ldx #0
@map:
    lda LV,x
    sta MAPN,x
    lda LV+256,x
    sta MAPN+256,x
    lda LV+512,x
    sta MAPN+512,x
    lda LV+768,x
    sta MAPN+768,x
    inx
    bne @map
@tail:
    lda LV+1024,x
    sta MAPN+1024,x
    inx
    bpl @tail
    ldx #0
@code:
    .repeat 6, i
    lda __RAYCODE_LOAD__+i*256,x
    sta __RAYCODE_RUN__+i*256,x
    .endrepeat
    inx
    bne @code
    rts

.import __RAYCODE_LOAD__, __RAYCODE_RUN__, __RAYCODE_SIZE__
.assert __RAYCODE_SIZE__ <= 1536, lderror, "ray code outgrew its copy loop"

; ---------------------------------------------------------------- one step of the game

game_tick:
    lda frozen
    beq :+
    rts
:   inc beat
    jsr read_pad
    lda over
    beq @playing
    dec overt
    bne @still
    jmp ending
@still:
    lda #0
    sta pad
@playing:
    jsr steer
    jsr walk
    jsr stand
    jsr doors
    jsr think
    jmp trigger

read_pad:
    lda pad
    sta padold
    lda #1
    sta $4016
    sta pad
    lsr
    sta $4016
:   lda $4016
    lsr
    rol pad
    bcc :-
    lda padold
    eor #$FF
    and pad
    sta padnew
    rts

; Turning and speeds ease in and out, so taps are small and holds are quick.
steer:
    lda pad
    and #BTN_B
    bne @strafe
    lda pad
    lsr
    bcs @right
    lsr
    bcs @left
    lda #0
    sta turnv
    beq @noturn
@right:
    lda turnv
    bmi :+
    cmp #TURN
    bcs @noturn
    adc #2
    bne @set
:   lda #2
    bne @set
@left:
    lda turnv
    beq :+
    bpl :+
    cmp #<-TURN+1
    bcc @noturn
    sbc #2
    bne @set
:   lda #<-2
@set:
    sta turnv
@noturn:
    lda theta
    clc
    adc turnv
    sta theta
    lda #0
    beq @side
@strafe:
    lda #0
    sta turnv
    lda pad
    lsr
    bcc :+
    lda #WALK
    bne @side
:   lsr
    lda #0
    bcc @side
    lda #<-WALK
@side:
    ldx #sspd
    jsr ease
    lda pad
    and #BTN_UP
    beq :+
    lda #WALK
    bne @go
:   lda pad
    and #BTN_DOWN
    beq @go
    lda #<-WALK
@go:
    ldx #fspd

; Moves the speed at zero page X a third of the way or so toward A.
ease:
    sec
    sbc 0,x
    beq @done
    bmi @down
    cmp #14
    bcc @add
    lda #14
    bne @add
@down:
    cmp #<-14
    bcs @add
    lda #<-14
@add:
    clc
    adc 0,x
    sta 0,x
@done:
    rts

; A * X, both signed, over 128 -> 16 bits in t0 (low) and A (high).
smul:
    sta t1
    stx t2
    sta $5205
    stx $5206
    lda $5205
    sta t0
    lda $5206
    ldx t1
    bpl :+
    sec
    sbc t2
:   ldx t2
    bpl :+
    sec
    sbc t1
:   asl t0
    rol
    rts

.macro ADD16 var
    pha
    lda t0
    clc
    adc var
    sta var
    pla
    adc var+1
    sta var+1
.endmacro

walk:
    lda #0
    sta movex
    sta movex+1
    sta movey
    sta movey+1
    lda theta
    clc
    adc #64
    tay
    ldx sine,y                  ; forward = (cos, sin), right = (-sin, cos)
    lda fspd
    beq @noforward
    jsr smul_speed
    ADD16 movex
    ldy theta
    ldx sine,y
    lda fspd
    jsr smul_speed
    ADD16 movey
@noforward:
    lda sspd
    beq @nosteps
    lda theta
    clc
    adc #64
    tay
    ldx sine,y
    lda sspd
    jsr smul_speed
    ADD16 movey
    lda theta
    eor #$80
    tay
    ldx sine,y
    lda sspd
    jsr smul_speed
    ADD16 movex
@nosteps:
    lda #0
    sta stopped
    ldx #3
@keep:
    lda px,x
    sta wasx,x
    dex
    bpl @keep
    ; one axis at a time, so walls are slid along
    lda px
    clc
    adc movex
    sta tryx
    lda px+1
    adc movex+1
    sta tryx+1
    lda movex
    ora movex+1
    beq @y
    lda py
    sta tryy
    lda py+1
    sta tryy+1
    lda movex+1
    jsr clear_x
    bcs @y
    lda tryx
    sta px
    lda tryx+1
    sta px+1
@y:
    lda movey
    ora movey+1
    beq @out
    lda px
    sta tryx
    lda px+1
    sta tryx+1
    lda py
    clc
    adc movey
    sta tryy
    lda py+1
    adc movey+1
    sta tryy+1
    lda movey+1
    jsr clear_y
    bcs @out
    lda tryy
    sta py
    lda tryy+1
    sta py+1
@out:
    lda stopped
    bne slide
    rts

; Along the slanted line instead, as far as this step goes that way, and a hair away from it.
slide:
    lda stopdir
    sta along
    jsr speed_toward            ; into the line, or out of it
    asl
    lda #<-NUDGE
    bcc :+
    lda #NUDGE
:   sta nudge
    lda along
    pha
    clc
    adc #64
    sta along
    jsr speed_toward
    sta glide
    lda #0
    sta movex
    sta movex+1
    sta movey
    sta movey+1
    lda glide
    jsr @add
    pla
    sta along
    lda nudge
    jsr @add
    lda wasx
    clc
    adc movex
    sta tryx
    lda wasx+1
    adc movex+1
    sta tryx+1
    lda wasy
    clc
    adc movey
    sta tryy
    lda wasy+1
    adc movey+1
    sta tryy+1
    lda #0                      ; the two corners on each side
    jsr clear_x
    bcs @stay
    lda #$80
    jsr clear_x
    bcs @stay
    ldx #3
@go:
    lda tryx,x
    sta px,x
    dex
    bpl @go
@stay:
    rts
@add:                           ; A = distance to go at angle `along`
    pha
    ldy along
    ldx sine,y
    jsr smul_speed
    ADD16 movey
    lda along
    clc
    adc #64
    tay
    ldx sine,y
    pla
    jsr smul_speed
    ADD16 movex
    rts

; The step's speed in the direction of angle `along` -> A
speed_toward:
    lda theta
    sec
    sbc along
    pha
    clc
    adc #64
    tay
    ldx sine,y                  ; cosine
    lda fspd
    jsr smul
    sta ahead
    pla
    tay
    ldx sine,y                  ; stepping right is a quarter turn on: minus the sine
    lda sspd
    jsr smul
    eor #$FF
    sec
    adc ahead
    rts

; Speeds are in 1/256 cells, so the product's high byte is the distance.
smul_speed:
    jsr smul
    sta t0
    asl
    lda #0
    bcc :+
    lda #$FF
:   rts

; Can the player's leading side move to tryx? A = direction (sign). Carry set: no.
clear_x:
    asl
    lda tryx
    bcs @left
    adc #RADIUS
    sta atx
    lda tryx+1
    adc #0
    bne @side
@left:
    sbc #RADIUS
    sta atx
    lda tryx+1
    sbc #0
@side:
    sta sprx                    ; cell column being entered
    lda tryy
    sec
    sbc #RADIUS
    sta aty
    lda tryy+1
    sbc #0
    tay
    ldx sprx
    jsr passable
    bcs @no
    lda tryy
    clc
    adc #RADIUS
    sta aty
    lda tryy+1
    adc #0
    tay
    ldx sprx
    jsr passable
@no:
    rts

clear_y:
    asl
    lda tryy
    bcs @up
    adc #RADIUS
    sta aty
    lda tryy+1
    adc #0
    bne @side
@up:
    sbc #RADIUS
    sta aty
    lda tryy+1
    sbc #0
@side:
    sta sprx
    tay
    lda tryx
    sec
    sbc #RADIUS
    sta atx
    lda tryx+1
    sbc #0
    tax
    jsr passable
    bcs @no
    ldy sprx
    lda tryx
    clc
    adc #RADIUS
    sta atx
    lda tryx+1
    adc #0
    tax
    jsr passable
@no:
    rts

; Sector of cell X, Y -> Y.
sector_at:
    lda row24lo,y
    sta cellp
    lda row24hi,y
    sta cellp+1
    txa
    tay
    lda (cellp),y
    tay
    rts

; Sector at the point atx, aty of cell X, Y -> Y.
sector_in:
    jsr sector_at
    lda #0
    sta touched
    cpy #CUT
    bcc :+
    inc touched
    jmp resolve
:   rts

; May the player stand at the point atx, aty of cell X, Y? Carry set: no. Touching a shut door
; opens it.
passable:
    jsr sector_in
    cpy #SOLID
    bcs @no
    lda fh,y
    sec
    sbc pfloor
    bcc @down
    cmp #STEP_UP+1
    bcs @no
@down:
    lda dtop,y                  ; no ducking under a door
    beq :+
    lda dstate,y
    cmp #2
    bne @shut
:   lda ch,y
    sec
    sbc fh,y
    cmp #HEADROOM
    bcc @low
    lda ch,y
    sec
    sbc pfloor
    bcc @no
    cmp #HEADROOM
    bcc @no
    clc
    rts
@low:
    lda dtop,y
    beq @no
@shut:
    lda dstate,y
    beq @open
    cmp #3
    bne @no
@open:
    lda #1
    sta dstate,y
    lda #SFX_DOOR
    sta sfxreq
@no:
    lda touched
    beq :+
    sta stopped
    lda cutdir
    sta stopdir
:   sec
    rts

floor_here:
    lda px
    sta atx
    lda py
    sta aty
    ldx px+1
    ldy py+1
    jmp sector_in

bobs:
    .byte 2, 3, 4, 3, 2, 1, 0, 1
; Floor under the player, a smooth eye on steps, and the bob.
stand:
    jsr floor_here
    lda fh,y
    sta pfloor
    clc
    adc #EYE_HEIGHT
    sec
    sbc eyebase
    beq @level
    bcc @fall
    cmp #7
    bcc @move
    lda #7
    bne @move
@fall:
    sta t0
    lda falling
    clc
    adc #GRAVITY
    sta falling
    adc t0
    bcs @land                   ; not as far as that
    lda falling
    eor #$FF
    adc #1
    jmp @move
@land:
    lda #0
    sta falling
    lda t0
@move:
    clc
    adc eyebase
    sta eyebase
@level:
    lda fspd
    ora sspd
    beq @still
    lda bobt
    clc
    adc #20
    sta bobt
    jmp @bob
@still:
    lda #0
    sta bobt
@bob:
    lda eyebase
    sta eye
    lda bobt
    lsr
    lsr
    lsr
    lsr
    lsr
    tay
    lda bobs,y
    sta bobbed
    rts

doors:
    ldx nsec
    dex
@next:
    lda dstate,x
    beq @skip
    cmp #2
    beq @open
    bcs @lower
    lda ch,x
    clc
    adc #16
    cmp dtop,x
    bcc @set
    lda #60
    sta dtimer,x
    lda #2
    sta dstate,x
    lda dtop,x
@set:
    sta ch,x
    cmp dtop,x                  ; carry: open, and its ceiling may go on on the other side
    lda #LEVEL_BANK
    sta $5115
    lda LV_COLS+576,x
    bcs :+
    lda LV_COLS+448,x
:   sta cid,x
    lda #0
    sta posed                   ; the view changes
    jmp @skip
@open:
    dec dtimer,x
    bne @skip
    cpx home                    ; never shut on the player
    bne @shut
    lda #20
    sta dtimer,x
    bne @skip
@shut:
    inc dstate,x
    bne @skip
@lower:
    cpx home
    beq @reopen
    lda ch,x
    sec
    sbc #6
    bcc @closed
    cmp fh,x
    beq @closed
    bcs @set
@closed:
    lda #0
    sta dstate,x
    lda fh,x
    jmp @set
@reopen:
    lda #1
    sta dstate,x
@skip:
    dex
    bpl @next
    rts

; ---------------------------------------------------------------- standing still

; The picture before, all of it, into the one being drawn
copy_view:
    lda wb
    eor #1
    sta $5114                   ; without bit 7, that is RAM
    ldx #COL_LAST
@next:
    .repeat ROWEND - ROW0, r
    lda $8000 + r*256,x
    sta $6000 + r*256,x
    lda $8020 + r*256,x
    sta $6020 + r*256,x
    .endrepeat
    .repeat 6, i
    lda VEIL + $2000 + i*32,x
    sta VEIL + i*32,x
    .endrepeat
    dex
    cpx #COL_FIRST
    bcc :+
    jmp @next
:   lda #STEPS_BANK
    sta $5114
    rts

; ---------------------------------------------------------------- imps and pickups

; Where thing X is from the camera, in 8.8 cells.
relative:
    lda xlo,x
    sec
    sbc px
    sta relx
    lda xhi,x
    sbc px+1
    sta relx+1
    lda ylo,x
    sec
    sbc py
    sta rely
    lda yhi,x
    sbc py+1
    sta rely+1
    rts

.macro ABS_CELLS var            ; A = whole cells away on one axis
    lda var+1
    bpl :+
    eor #$FF
:
.endmacro

think:
    lda ouch
    beq :+
    dec ouch
:   lda yay
    beq :+
    dec yay
:   ldx round
    jsr measure
    jsr measure
    stx round
    ldx #THINGS-1
@next:
    lda state,x
    cmp #HAPPY
    beq @glad                   ; also when nobody is near: the end waits for the last one
    ldy close,x
    beq @idle
    cmp #GRUMPY
    beq @near
    txa                         ; what only waits for the player gets every other picture
    eor beat
    lsr
    bcc @near
@idle:
    dex
    bpl @next
    rts

@glad:
    dec timer,x
    bne @idle
    lda #0
    sta kind,x
    sta close,x
    sta state,x
    dec grumpy
    bne @idle
    lda #1
    jsr finish
    jmp @skip

@near:
    jsr relative
    ABS_CELLS relx
    sta t0
    ABS_CELLS rely
    sta t1
    ldy kind,x
    cpy #IMP
    beq @imp
    ; a pickup, taken by walking over it
    ora t0
    bne @go
    lda relx
    eor relx+1
    bmi @go                     ; more than half a cell away
    lda rely
    eor rely+1
    bmi @go
    jsr same_floor
    bcs @go
    ldy kind,x
    lda #0
    sta kind,x
    sta close,x
    lda #14
    sta yay
    cpy #HEART
    bne @star
    lda hearts
    clc
    adc #15
    jsr cap
    sta hearts
    jmp @got
@star:
    lda stars
    clc
    adc #20
    jsr cap
    sta stars
@got:
    lda #SFX_PICKUP
    sta sfxreq
@go:
    jmp @skip

@imp:
    lda state,x
    cmp #ASLEEP
    bne @chase
    lda t0
    clc
    adc t1
    cmp #5
    bcs @go
    lda seen,x                  ; wakes when it could see you too
    beq @go
    lda #GRUMPY
    sta state,x
    lda #SFX_IMP
    sta sfxreq
@chase:
    lda t0
    ora t1
    beq @close
    inc timer,x
    lda relx
    ldy relx+1
    jsr toward
    sta tryx
    sty tryx+1
    lda rely
    ldy rely+1
    jsr toward
    sta tryy
    sty tryy+1
    lda xlo,x
    sec
    sbc tryx
    sta tryx
    lda xhi,x
    sbc tryx+1
    sta tryx+1
    cmp xhi,x                   ; mostly it stays in its cell
    beq @side
    lda yhi,x
    tay
    lda tryx+1
    jsr imp_fits
    bcs :+
@side:
    lda tryx
    sta xlo,x
    lda tryx+1
    sta xhi,x
:   lda ylo,x
    sec
    sbc tryy
    sta tryy
    lda yhi,x
    sbc tryy+1
    sta tryy+1
    cmp yhi,x
    beq @ahead
    tay
    lda xhi,x
    jsr imp_fits
    bcs @skip
@ahead:
    lda tryy
    sta ylo,x
    lda tryy+1
    sta yhi,x
    jmp @skip
@close:                         ; within a cell: headbutt now and then
    inc timer,x
    lda timer,x
    and #15
    bne @skip
    lda over
    bne @skip
    jsr same_floor
    bcs @skip
    lda #SFX_OUCH
    sta sfxreq
    lda #8
    sta ouch
    lda hearts
    sec
    sbc #5
    beq @empty
    bcs @hurt
@empty:
    lda #2
    jsr finish
    lda #0
@hurt:
    sta hearts
@skip:
    dex
    bmi :+
    jmp @next
:   rts

; Is thing X near the player? It takes a second to get around to all of them, so this reaches
; farther than anything shows. Then on to the next one.
measure:
    lda kind,x
    beq @far
    lda xhi,x
    sec
    sbc px+1
    clc
    adc #CLOSE
    cmp #2*CLOSE+1
    bcs @far
    lda yhi,x
    sec
    sbc py+1
    clc
    adc #CLOSE
    cmp #2*CLOSE+1
    bcs @far
    lda #1
    bne :+
@far:
    lda #0
    sta seen,x
:   sta close,x
    dex
    bpl :+
    ldx #THINGS-1
:   rts

; Does thing X stand about as high as the player? Carry set: no. Keeps X.
same_floor:
    stx savend
    lda xlo,x
    sta atx
    lda ylo,x
    sta aty
    ldy yhi,x
    lda xhi,x
    tax
    jsr sector_in
    ldx savend
    lda fh,y
    sec
    sbc pfloor
    bcs :+
    eor #$FF
    adc #1
:   cmp #REACH
    rts

cap:
    cmp #99
    bcc :+
    lda #99
:   rts

; One step toward an offset (A low, Y high): its sign times the imp's speed.
toward:
    cpy #0
    bne :+
    cmp #96
    bcs @plus
    lda #0
    tay
    rts
:   tya
    bmi @minus
@plus:
    lda #10
    ldy #0
    rts
@minus:
    lda #<-10
    ldy #$FF
    rts

; May imp X enter cell A, Y? Carry set: no. Keeps X.
imp_fits:
    stx t2
    tax
    jsr sector_at
    cpy #SOLID
    bcs @no
    lda ch,y
    sec
    sbc fh,y
    cmp #HEADROOM
    bcc @blocked
    lda fh,y
    sta t0
    sty t1
    ldx t2
    lda yhi,x
    tay
    lda xhi,x
    tax
    jsr sector_at
    lda t0
    sec
    sbc fh,y
    bcc @drop
    cmp #STEP_UP+1
    ldx t2
    rts
@drop:
    ldx t2
    rts
@blocked:
    sec
@no:
    ldx t2
    rts

finish:
    sta over
    lda #100
    sta overt
    lda over
    cmp #1
    bne :+
    lda #100
    sta yay
    lda #SFX_WIN
    sta sfxreq
    rts
:   lda #SFX_LOSE
    sta sfxreq
    rts

; The wand: hits whatever the last picture had in the middle.
trigger:
    lda firet
    beq @ready
    dec firet
    rts
@ready:
    lda pad
    and #BTN_A
    beq @out
    lda stars
    beq @out
    dec stars
    lda #5
    sta firet
    lda #SFX_FIRE
    sta sfxreq
    ldx target
    bmi @out
    lda #GRUMPY
    sta state,x
    dec love,x
    bne @out
    lda #HAPPY
    sta state,x
    lda #24
    sta timer,x
    lda #14
    sta yay
    lda #SFX_HAPPY
    sta sfxreq
    rts
@out:
    rts

; ---------------------------------------------------------------- sprites

; Fills the sprite page for the picture that was just drawn.
draw_sprites:
    jsr put_wand
    lda #WAND_SPRITES*4
    sta oami
    lda #$FF
    sta target
    jsr find_things
    ; nearest first, so they win the sprite slots
@pick:
    ldy nfound
    beq @done
    dey
    lda #0
    ldx #$FF
@best:
    cmp fscale,y
    bcs :+
    lda fscale,y
    sty found_at
    ldx found,y
:   dey
    bpl @best
    txa
    bmi @done
    jsr draw_thing
    ldy found_at
    lda #0
    sta fscale,y
    lda oami
    cmp #200
    bcc @pick
@done:
    ; hide what the last picture in this page used beyond that
    ldx wb
    ldy oami
    tya
    pha
@hide:
    tya
    cmp oamend,x
    bcs @hidden
    lda #$F8
    sta OAM,y
    iny
    iny
    iny
    iny
    bne @hide
@hidden:
    pla
    sta oamend,x
    rts

; The wand and the aim always sit in the first slots. It sways with the steps.
WAND_SPRITES = SPR_WAND_COLS * SPR_WAND_ROWS + 1

put_wand:
    lda bobt
    tay
    lda bob,y
    bpl :+
    eor #$FF
    clc
    adc #1
:   clc
    adc #127
    .repeat SPR_WAND_ROWS, r
    .repeat SPR_WAND_COLS, c
    sta OAM + (c*SPR_WAND_ROWS + r)*4
    .endrepeat
    .if r < SPR_WAND_ROWS-1
    clc
    adc #16
    .endif
    .endrepeat
    lda bobt
    lsr
    tay
    lda sway,y
    clc
    adc #158
    .repeat SPR_WAND_COLS, c
    .repeat SPR_WAND_ROWS, r
    sta OAM + (c*SPR_WAND_ROWS + r)*4 + 3
    .endrepeat
    .if c < SPR_WAND_COLS-1
    clc
    adc #8
    .endif
    .endrepeat
    ldx #0
    lda firet
    cmp #3
    bcc :+
    ldx #SPR_WAND_COLS*SPR_WAND_ROWS
:   .repeat SPR_WAND_COLS*SPR_WAND_ROWS, i
    lda wand_tiles+i,x
    sta OAM + i*4 + 1
    .endrepeat
    lda #1
    .repeat WAND_SPRITES, i
    sta OAM + i*4 + 2
    .endrepeat
    lda #92
    sta OAM + (WAND_SPRITES-1)*4
    lda #<(SPR_AIM*2) | (SPR_AIM >> 7)
    sta OAM + (WAND_SPRITES-1)*4 + 1
    lda #124
    sta OAM + (WAND_SPRITES-1)*4 + 3
    rts

.macro SPRITE_TILES first, count
    .repeat count, i
    .byte <((first+i)*2) | ((first+i) >> 7)
    .endrepeat
.endmacro
wand_tiles:
    SPRITE_TILES SPR_WAND, SPR_WAND_COLS*SPR_WAND_ROWS
    SPRITE_TILES SPR_WANDFIRE, SPR_WAND_COLS*SPR_WAND_ROWS

; A = |A * direction| for a direction split into size and sign, high byte only.
.macro TIMES size
    sta $5205
    lda size
    sta $5206
    lda $5206
.endmacro

; dest = A with the sign of (s1 eor s2)
.macro SIGNED s1, s2
    sta t0
    lda s1
    eor s2
    bpl :+
    lda #0
    sec
    sbc t0
    sta t0
:   lda t0
.endmacro

; Lists the things in view with their scale and screen column.
find_things:
    lda #STEPS_BANK
    sta $5114
    lda #0
    sta nfound
    ; the view direction, as sizes and signs
    ldy theta
    lda sine,y
    sta sins
    lda turn,y
    sta sinm
    tya
    clc
    adc #64
    tay
    lda sine,y
    sta coss
    lda turn,y
    sta cosm
    ldx #THINGS-1
@thing:
    stx thing
    lda close,x
    beq @skip
    lda #0
    sta seen,x
    beq :+
@skip:
    dex
    bpl @thing
    rts
:   ; offsets as size and sign; more than 7 cells away is all haze
    lda xlo,x
    sec
    sbc px
    sta relx
    lda xhi,x
    sbc px+1
    sta dxs
    bpl :+
    eor #$FF
    tay
    lda relx
    eor #$FF
    sta relx
    tya
:   cmp #7
    bcs @skip
    sta relx+1
    lda ylo,x
    sec
    sbc py
    sta rely
    lda yhi,x
    sbc py+1
    sta dys
    bpl :+
    eor #$FF
    tay
    lda rely
    eor #$FF
    sta rely
    tya
:   cmp #7
    bcs @skip
    sta rely+1
    lda dxs                     ; behind, both ways
    eor coss
    bpl :+
    lda dys
    eor sins
    bmi @skip
:   lda rely+1
    ; to one byte each: 1/32 cells, or 1/64 and 1/128 up close
    ora relx+1
    ldy #3
    cmp #4
    bcs :+
    dey
    cmp #2
    bcs :+
    dey
:   sty t2
:   lsr relx+1
    ror relx
    lsr rely+1
    ror rely
    dey
    bne :-
    ; depth = dx*cos + dy*sin
    lda relx
    TIMES cosm
    SIGNED dxs, coss
    sta t1
    lda rely
    TIMES sinm
    SIGNED dys, sins
    clc
    adc t1
    bmi @unseen
    cmp #5
    bcc @unseen
    tay
    ldx t2                      ; scale: one octave more for each finer step
    lda zscale,y
    sta sprs
    clc
    adc zstep-1,x
    bcs :+
    cpx #3                      ; the coarsest step takes away: too far for a byte
    beq @unseen
    bne :++
:   cpx #1                      ; the finest one adds: too close
    beq @unseen
:   cmp #S_FAR
    bcc @unseen
    cmp #S_BIAS + 120
    bcs @unseen
    sta sprscale
    jmp @sideways
@unseen:
    ldx thing
    jmp @skip
@sideways:
    ; sideways = dy*cos - dx*sin
    lda rely
    TIMES cosm
    SIGNED dys, coss
    sta t1
    lda relx
    TIMES sinm
    SIGNED dxs, sins
    eor #$FF
    sec
    adc t1
    sta sideways
    bpl :+
    eor #$FF
:   asl                         ; to height units, for the log
    bcc :+
    lda #255
:   tay
    lda logt,y
    clc
    adc sprs
    tay
    lda #0
    adc #>expx
    sta cellp+1
    lda #<expx
    sta cellp
    lda (cellp),y
    cmp #124
    bcs @skip2
    bit sideways
    bpl :+
    eor #$FF
:   clc
    adc #128
    ldy nfound
    sta fcol,y
    lda sprscale
    sta fscale,y
    lda thing
    sta found,y
    tax
    lda #1
    sta seen,x
    inc nfound
    lda nfound
    cmp #FOUND_MAX
    bcs @full
    jmp @skip
@skip2:
    ldx thing
    jmp @skip
@full:
    rts

zstep: .byte 45, 0, <-45

; Picks a size for thing X, stands it on its floor and draws it. Keeps X.
draw_thing:
    stx savend
    ldy found_at
    lda fscale,y
    sta sprs
    lda fcol,y
    sta sprx
    ; its floor on screen
    lda xlo,x
    sta atx
    lda ylo,x
    sta aty
    ldy yhi,x
    lda xhi,x
    tax
    jsr sector_in
    lda eye
    sec
    sbc fh,y
    bcc @above
    tay
    lda logt,y
    beq @level
    clc
    adc sprs
    LOOKUP expf
    jmp @stands
@level:
    lda #VIEW_LINES / 2
    bne @stands
@above:
    eor #$FF
    adc #1
    tay
    lda logt,y
    clc
    adc sprs
    LOOKUP expc
    beq @hidden
@stands:
    clc
    adc #TOP_ROW * 8
    sec
    sbc bobbed
    sta sprbot
    ldx savend
    ldy kind,x
    dey
    beq @imp
    dey
    php
    lda #1
    plp
    beq :+
    lda #3
:   sta sprattr
    ldy #0
    lda sprs
    cmp #S_BIAS + 6
    bcs :+
    iny
    cmp #S_BIAS - 31
    bcs :+
    iny
:   lda heart_pat,y
    pha
    lda sprattr
    lsr
    lsr
    pla
    bcc :+
    lda star_pat,y
:   ldx heart_cols,y
    pha
    lda heart_rows,y
    tay
    pla
    jsr put_sprite
@hidden:
    ldx savend
    rts

@imp:
    lda savend                  ; every other imp is mint
    lsr
    lda #0
    bcc :+
    lda #2
:   sta sprattr
    ldy #0
    lda sprs
@size:
    cmp imp_scale,y
    bcs @sized
    iny
    cpy #4
    bne @size
@sized:
    ; a clear shot? centered, awake to being loved, and nothing in front
    lda state,x
    cmp #HAPPY
    beq @glad
    lda target
    bpl @step
    lda sprx
    sec
    sbc #128
    bcs :+
    eor #$FF
    adc #1
:   cmp imp_half,y
    bcs @step
    lda sprs
    cmp zbuf+16
    bcc @step
    ldx #16
    jsr veil
    bcs @clear
    lda imp_rows,y              ; its middle has to show
    asl
    asl
    asl
    eor #$FF
    sec
    adc sprbot
    sbc #8
    cmp t0
    bcc @step
    cmp t1
    bcs @step
@clear:
    lda savend
    sta target
@step:
    ldx savend
    lda timer,x
    and #4
    beq @walkb
    lda imp_a,y
    jmp @put
@walkb:
    lda imp_b,y
    jmp @put
@glad:                          ; floats up, then hearts
    lda #24
    sec
    sbc timer,x
    asl
    eor #$FF
    sec
    adc sprbot
    sta sprbot
    lda timer,x
    cmp #9
    bcs :+
    lda #1
    sta sprattr
    lda #SPR_SPARKLE
    ldx #SPR_SPARKLE_COLS
    ldy #SPR_SPARKLE_ROWS
    jsr put_sprite
    ldx savend
    rts
:   lda imp_c,y
@put:
    pha
    ldx imp_cols,y
    lda imp_rows,y
    tay
    pla
    jsr put_sprite
    ldx savend
    rts

imp_scale:  .byte S_BIAS + 13, S_BIAS - 10, S_BIAS - 32, S_BIAS - 67
imp_half:   .byte 24, 17, 13, 9, 6
imp_a:      .byte SPR_IMP48A, SPR_IMP32A, SPR_IMP24A, SPR_IMP16A, SPR_IMP8A
imp_b:      .byte SPR_IMP48B, SPR_IMP32B, SPR_IMP24B, SPR_IMP16B, SPR_IMP8B
imp_c:      .byte SPR_IMP48C, SPR_IMP32C, SPR_IMP24C, SPR_IMP16C, SPR_IMP8C
imp_cols:   .byte SPR_IMP48A_COLS, SPR_IMP32A_COLS, SPR_IMP24A_COLS, SPR_IMP16A_COLS, SPR_IMP8A_COLS
imp_rows:   .byte SPR_IMP48A_ROWS, SPR_IMP32A_ROWS, SPR_IMP24A_ROWS, SPR_IMP16A_ROWS, SPR_IMP8A_ROWS
heart_pat:  .byte SPR_HEART24, SPR_HEART16, SPR_HEART8
star_pat:   .byte SPR_STAR24, SPR_STAR16, SPR_STAR8
heart_cols: .byte SPR_HEART24_COLS, SPR_HEART16_COLS, SPR_HEART8_COLS
heart_rows: .byte SPR_HEART24_ROWS, SPR_HEART16_ROWS, SPR_HEART8_ROWS

; Sprite in row i of a column whose first tile is X. Y = its place in OAM.
.macro SPRITE_PART i
    lda sprys+i-1
    sta OAM + (i-1)*4,y
    txa
    .if i > 1
    clc
    adc #2*(i-1)
    .endif
    sta OAM + (i-1)*4 + 1,y
    lda sprattr
    sta OAM + (i-1)*4 + 2,y
    lda sprx
    sta OAM + (i-1)*4 + 3,y
.endmacro

; Picture A, X columns by Y rows (3 at most), standing on sprbot and centered on sprx. Columns
; behind a nearer wall are left out.
put_sprite:
    sta sprpat
    stx sprcol
    sty sprrow
    txa
    asl
    asl
    eor #$FF
    sec
    adc sprx
    sta sprx
    tya
    asl
    asl
    eor #$FF
    sec
    adc #253                    ; there have to be this many slots left
    sta sprlast
    ldx sprrow
    lda sprbot
@line:
    sec
    sbc #16
    tay
    cmp #TOP_ROW * 8 + VIEW_LINES ; keep out of the status bar
    bcc :+
    lda #$F9
:   sbc #0                      ; sprites show one line late
    sta sprys-1,x
    tya
    dex
    bne @line
@column:
    lda sprx
    cmp #16
    bcc @next
    cmp #233
    bcs @next
    adc #4
    lsr
    lsr
    lsr
    tay
    lda sprs
    cmp zbuf,y
    bcc @next
    ldy oami
    cpy sprlast
    bcs @full
    lda sprpat                  ; pattern table goes in bit 0
    asl
    adc #0
    tax
    lda sprrow
    lsr
    beq @one
    bcc @two
    SPRITE_PART 3
@two:
    SPRITE_PART 2
@one:
    SPRITE_PART 1
    jsr trim
    lda sprrow
    asl
    asl
    adc oami
    sta oami
@next:
    lda sprpat
    clc
    adc sprrow
    sta sprpat
    lda sprx
    clc
    adc #8
    sta sprx
    dec sprcol
    beq @full
    jmp @column
@full:
    rts

; Takes away what a step or an arch hides of the column of sprites at Y.
trim:
    lda sprx
    clc
    adc #4
    lsr
    lsr
    lsr
    tax
    jsr veil
    bcs @open
    ldx #0
@trim:
    lda sprys,x
    cmp t0
    bcc @behind
    cmp t1
    bcc @seen
@behind:
    lda #$F8
    sta OAM,y
@seen:
    iny
    iny
    iny
    iny
    inx
    cpx sprrow
    bne @trim
@open:
    rts

; What is in front of a thing at scale `sprs` in column X, but not all the way up? Carry clear: a
; step or an arch, and the thing's tiles show from t0 to t1-1. Keeps Y.
veil:
    lda exact,x
    bne :+
    dex                         ; borrowed
:   lda sprs
    cmp FAR_VEIL,x
    bcc @far
    cmp VEIL,x
    bcs @out
    lda VEIL_END,x
    pha
    lda VEIL_TOP,x
    jmp @lines
@far:
    lda FAR_VEIL+VEIL_END-VEIL,x
    pha
    lda FAR_VEIL+VEIL_TOP-VEIL,x
@lines:
    clc                         ; a tile that is half hidden goes
    adc #TOP_ROW*8 - 8
    sec
    sbc bobbed
    sta t0
    pla
    clc
    adc #TOP_ROW*8 - 8
    sec
    sbc bobbed
    sta t1
    clc
@out:
    rts

; ---------------------------------------------------------------- status bar

; Works out the digits and face when something changed; the upload copies them while the
; screen is blanked.
status:
    ldy #0
    lda ouch
    beq :+
    ldy #32
    bne @mood
:   lda yay
    beq :+
    ldy #16
    bne @mood
:   lda hearts
    cmp #20
    bcs @mood
    ldy #48
@mood:
    tya
    eor hearts
    asl
    eor stars
    cmp hudlast                 ; a cheap fingerprint of all three
    bne :+
    rts
:   sta hudlast
    sty mood
    lda hearts
    ldx #0
    jsr two_digits
    lda stars
    ldx #4
    jsr two_digits
    lda mood
    clc
    adc #FACES
    ldx #0
@copy:
    sta hudface,x
    clc
    adc #1
    inx
    cpx #16
    bne @copy
    lda #3
    sta hudgo
    rts

; A = 0..99, X = where in each row its two digits go.
two_digits:
    ldy #0
:   cmp #10
    bcc :+
    sbc #10
    iny
    bne :-
:   pha
    tya
    jsr @one
    pla
    inx
    inx
@one:
    asl
    sta t0
    asl
    adc t0                      ; six tiles a digit
    adc #DIGITS
    sta hudtop,x
    adc #1
    sta hudtop+1,x
    adc #1
    sta hudmid,x
    adc #1
    sta hudmid+1,x
    adc #1
    sta hudlow,x
    adc #1
    sta hudlow+1,x
    rts
