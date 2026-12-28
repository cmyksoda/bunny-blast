; The renderer: one ray per 8-pixel column, front to back, straight into tile numbers.
;
; Rows are kept as pages of the compose buffer (ROW0 = top of the view), so a row number
; can be stored straight into a pointer's high byte.

STEPS_BANK = $80 | B_STEPS      ; what $8000 shows unless something else is being looked up
LOGS_BANK  = $80 | B_LOGS
STRIPS_BANK = 84
DRAW_BANK  = 83                 ; the same for $C000
SOLID      = 48                 ; first solid sector id
CUT        = 64                 ; first number of a cell with a slanted line through it
ROWMID     = ROW0 + 10          ; first row below the horizon
ROWEND     = ROW0 + 20
DISTS      = 7                  ; edges come in this many distances
FLATFAR    = $C000 + 21 * 256   ; in every view angle's bank, after its other tables
FLATCODE   = FLATFAR + FAR_LOGS

; What odd columns need to know about the walls beside them. Each row of tiles leaves most of its
; page free.
colnew     = $6040              ; 0: it isn't one of the tables'
colhi      = $6060              ; its `wdp`
collo      = $6080
colplace   = $60A0
colfrom    = $60C0              ; rows that show it
colto      = $60E0              ; 0: nothing is in front of it, and all of it shows
colabove   = $6140              ; and what the tiles at its ends have beside them
colbelow   = $6160
colcur     = $6180              ; the sector before it
colceil    = $61A0              ; first row under the ceiling, 0 if there is more than one

; X = col
.macro REMEMBER
    lda new
    sta colnew,x
    lda wdp+1
    sta colhi,x
    lda wdp
    sta collo,x
    lda uu
    sta colplace,x
    lda cur
    sta colcur,x
.endmacro

MAPN = $7400                    ; cells, row by row
MAPT = MAPN + 576               ; the same cells, column by column

.macro CODEBANK n
    lda #$80 | n
    sta cbank
    sta $5116
.endmacro

.segment "CODE"

; ---------------------------------------------------------------- frame setup

render_frame:
    lda px
    sta fxp
    eor #$FF
    sta fxm
    lda py
    sta fyp
    eor #$FF
    sta fym

    ; column data for this view angle
    lda theta
    and #31
    ora #$80
    ldx #14
@thp:
    sta p_oct+1,x
    dex
    dex
    bpl @thp

    CODEBANK STRIPS_BANK
    jsr gridlines
    jsr heights
    jsr aim_windows
    jsr floor_axes

    lda theta
    lsr
    lsr
    lsr
    lsr
    lsr
    ora #$80 | B_THETA
    sta thbank
    CODEBANK DRAW_BANK
    lda #$FF                    ; no ray direction yet, and no wall
    sta octv
    sta wcol
    lda theta                   ; walls along the map's axes
    jsr lean_page
    sta leanlo
    lda wdp+1
    sta leanhi
    lda theta
    clc
    adc #64
    jsr lean_page
    sta leanlo+1
    lda wdp+1
    sta leanhi+1
    ldx #5
    lda posed
    beq @moved
@same:
    lda px,x
    cmp pose,x
    bne @moved
    dex
    bpl @same
    jmp still_view
@moved:
    ldx #5
:   lda px,x
    sta pose,x
    dex
    bpl :-
    stx posed
    inx
    stx colnew+COL_LAST+1       ; nothing to borrow there
    txa
    .repeat COL_LAST-COL_FIRST+1, c
    sta VEIL+COL_FIRST+c
    sta FAR_VEIL+COL_FIRST+c
    .endrepeat
    ; Every other column first, and those between two that show the same wall
    lda #COLUMNS_ODD
    sta left
    lda #COL_LAST-1
    sta col
@even:
    lda #$80
    sta again
    jsr column
    bit again
    bmi :+
    jsr between
:   dec col
    dec col
    lda col
    cmp #COL_FIRST
    bcs @even
    ; Then the ones between two different walls, which need rays. Unless there isn't time for all of
    ; the others: then those come first, halfway between their neighbors, which costs half as much.
    ldx #15
    stx nfar
    ldx #0
    stx nflat
    stx rushed
    lda ready
    ora frozen
    bne :+
    ldy ticks
    lda left
    cmp roomy,y
    bcc :+
    inc rushed
:
    ldx #COLUMNS_ODD-1
@odd:
    stx odd
    ldy odds,x
    lda done,y
    bne @drawn
    ldx #0
    lda colnew-1,y
    beq :+
    cmp colnew+1,y
    bne :+
    lda colhi-1,y
    cmp colhi+1,y
    bne :+
    inx                         ; the same wall on both sides
:   cpx rushed
    beq @now
    ldx nflat                   ; the others wait
    tya
    sta flats,x
    inc nflat
    bne @next
@drawn:
    lda #0
    sta done,y
    beq @next
@now:
    sty col
    txa
    bne :+
    jsr odd_column
    jmp @next
:   ; Far away, where walls are plain, a borrowed one shows least: those are last
    lda zbuf-1,y
    cmp #S_PLAIN
    bcs :+
    ldx nfar
    tya
    sta flats,x
    dec nfar
    bne @next
:   jsr quick_column
@next:
    ldx odd
    dex
    bpl @odd
    ldx #0
@rest:
    cpx nflat
    beq @far
    stx odd
    lda flats,x
    sta col
    jsr odd_column
    ldx odd
    inx
    bne @rest
@far:
    ldx #15
:   cpx nfar
    beq @done
    stx odd
    lda flats,x
    sta col
    jsr quick_column
    ldx odd
    dex
    bne :-
@done:
    rts

; The same view again: its borrowed columns get walls of their own now, as far as there is time.
still_view:
    CODEBANK GAME_BANK
    jsr copy_view
    CODEBANK DRAW_BANK
    lda #COL_LAST
    sta col
@next:
    ldy col
    lda exact,y
    bne @skip
    lda ready                   ; the last picture still waits its turn: plenty of time
    bne :+
    lda ticks
    cmp #LAST_TICK
    bcs @out
:   lda #0
    sta wcol
    jsr column
@skip:
    dec col
    lda col
    cmp #COL_FIRST
    bcs @next
@out:
    rts

; From the left and right edges inward. The last one is drawn first.
odds:
    .byte 3, 29, 5, 27, 7, 25, 9, 23, 11, 21, 13, 19, 15, 17
COLUMNS_ODD = * - odds
.assert COLUMNS_ODD * 2 = COL_LAST - COL_FIRST + 1, error

; Always the second kind of those below
quick_column:
    dec left
    .ifndef PATIENT
    lda ticks
:   cmp #TICKS*3-1
    bcc :+
    sbc #TICKS
    bcs :-
:   tax
    jmp late_column
    .else
    jmp whole_column
    .endif

; The column `col`, or in a busy view that is running late, the wall of the one to its left with a
; floor of its own. X = ticks for `late_column`.
odd_column:
    dec left
    lda ready                   ; the last picture still waits its turn: plenty of time
    ora frozen
    bne @full
    lda ticks
@past:
    cmp #TICKS*3-1
    bcc :+
    sbc #TICKS                  ; too late for this video frame, so there is another one to fill
    bcs @past
:   tax
    lda nfound                  ; sprites come last, and a crowd of them needs a while
    cmp #CROWD
    bcc :+
    cpx #TICKS*3-2
    bcs :+
    inx
:   lda left
    cmp hurry,x
    .ifndef PATIENT             ; to measure what whole pictures take
    bcs late_column
    .endif
@full:
whole_column:
    lda #0
    sta wcol
    jmp column

late_column:
    stx idx
    ldy col
    lda #0
    sta exact,y
    lda zbuf-1,y
    sta zbuf,y
    cpx #LAST_TICK              ; about to miss the video frame: all of it is borrowed
    bcc :+
    lda left
    cmp rush,x
    bcc :+
    ldx #ROWEND
    stx lim
    jmp copy_column
:   ldx colnew-1,y
    beq @behind
    lda colto-1,y
    bne @behind
    jsr halfway
    bcs @behind
    ; Nothing is in front of that wall, so this one can be whole.
    jsr own_axes
    ldx colcur-1,y
    stx cur
    lda fpal,x
    eor wtint
    sta wfloor
    lda cpal,x
    eor wtint
    sta wceil
    lda #0
    sta bopen
    sta topen
    sta mixed
    lda #ROW0
    sta toprow
    lda #ROWEND
    sta botend
    jmp to_strip

@behind:                        ; its floor, ceiling, and wall are its own as far as that is known
    ldy col
    ldx floortop-1,y
    stx lim
    jsr copy_column
    ldy col
    lda colceil-1,y
    sta rfrom
    ldx idx
    lda left
    cmp rush,x
    bcs @wall
    lda colnew-1,y
    beq @wall
    jsr halfway
    bcs @wall
    lda colabove-1,y
    sta wabove
    lda colbelow-1,y
    sta wbelow
    lda colfrom-1,y
    sta toprow
    lda colto-1,y
    sta botend
    ldx colcur-1,y
    stx cur
    CODEBANK STRIPS_BANK
    jsr strip_part
    CODEBANK DRAW_BANK
@wall:
    jsr own_axes
    lda #STEPS_BANK
    sta $5114
    lda #ROW0
    sta toprow
    ldx lim
    cpx #ROWEND
    bcs @ceiling
    lda floorlh-1,y
    sta lh
    lda floorpal-1,y
    sta spal
    lda #ROWEND
    sta botend
    lda floorceil-1,y
    cmp #ALONE
    bne :+
    jsr lone_rows
    jmp @ceiling
:   pha
    and #$C0 | TWIN
    sta cflip
    txa                         ; the ceiling is done as far as this floor goes,
    eor #$FF
    clc
    adc #ROW0 + ROWEND + 1
    sta toprow
    jsr both_rows
    pla
    and #LINED
    beq @ceiling
    dec toprow                  ; but where that ends there may be a line
    ldy col
    lda colceil-1,y
    bne @ceiling
    sta jv
    lda toprow
    sta jv+1
    dey
    lda (jv),y
    iny
    sta (jv),y
    tya
    clc
    adc #31
    tay
    lda (jv),y
    iny
    sta (jv),y
@ceiling:
    ldy col
    lda colceil-1,y
    beq @done
    lda rfrom
    sta rend
    cmp toprow
    beq @done
    bcc @done
    ldx colcur-1,y
    stx cur
    lda lc,x
    sta lh
    lda cpal,x
    sta spal
    jmp ceil_rows
@done:
    rts

; Rows ROW0 to lim-1 of the column to the left
copy_column:
    lda copies_lo-ROW0,x
    sta jv
    lda copies_hi-ROW0,x
    sta jv+1
    ldx col
    jmp (jv)

; What floors and ceilings need to know about this column. Leaves it in Y.
own_axes:
    lda thbank
    sta $5114
    ldy col
    tya
    ora #32
    sta colx
    lda (p_lu),y
    sta lu
    lda (p_lv),y
    sta lv
    lda (p_oct),y
    cmp octv
    beq :+
    jmp new_octant
:   rts

LOOSE = 16                      ; steps in scale that two columns may be apart for one in between

; Do the columns on both sides show the same wall? Then `s` and `uu` lie halfway between theirs.
; Carry set: no. Leaves the column in Y.
halfway:
    ldy col
    ldx colnew-1,y
    txa
    cmp colnew+1,y
    bne @no
    lda colhi-1,y
    cmp colhi+1,y
    bne @no
    sta wdp+1
    lda collo-1,y
    cmp collo+1,y
    bne @no
    sta wdp
    lda zbuf-1,y
    sec
    sbc zbuf+1,y
    clc
    adc #LOOSE
    cmp #2*LOOSE+1
    bcs @no
    lda zbuf-1,y
    adc zbuf+1,y                ; carry is clear
    ror
    sta s
    sta zbuf,y
    lda colplace+1,y
    sec
    sbc colplace-1,y
    lsr
    clc
    adc colplace-1,y
    sta uu
    stx new
    jsr wall_colors
    ldy col
    clc
    rts
@no:
    sec
    rts

.segment "STRIPS"               ; there is room
; Scale at the first 13 gridlines in each direction.
gridlines:
    lda #LOGS_BANK
    sta $5114
.macro GRID frac, dest, back
    ldx frac
    .repeat 13, n
    lda $8000 + (P_LX+n)*256, x
    .if back
    sta dest + 22 - n
    .else
    sta dest + n
    .endif
    .endrepeat
.endmacro
    GRID fxp, lxp, 0
    GRID fxm, lxm, 1
    GRID fyp, lyp, 0
    GRID fym, lym, 1
    rts

; Log height of the eye above every floor and below every ceiling, and what the tables know about
; the walls around it: all of them, or just their upper ends.
FULL   = $80
ROOFED = $40
heights:
    lda #STEPS_BANK
    sta $5114
    ldy nsec
    dey
@next:
    lda eye
    sec
    sbc fh,y
    bcs @seen
    lda #0
@seen:
    tax
    lda logt,x
    sta lf,y
    lda ch,y
    sec
    sbc eye
    bcs @seenc
    lda #0
@seenc:
    tax
    lda logt,x
    sta lc,y
    ldx #0
    lda rpat,y
    and #OUTSIDE
    bne :+
    lda ch,y
    sec
    sbc eye
    cmp #STRIP_TALL - STRIP_EYE
    bne :+
    ldx #ROOFED
    lda eye
    sbc fh,y
    cmp #STRIP_EYE
    bne :+
    ldx #FULL | ROOFED
:   txa
    sta full,y
    lda eye                     ; water has tiles for the usual height
    sec
    sbc fh,y
    eor #STRIP_EYE
    beq :+
    lda #0
    beq :++
:   lda rpat,y
    and #WATERY
    beq :+
    lda #TWIN
:   ora fpal,y
    sta fflat,y
    dey
    bpl @next
    rts

; Point the ray code's map reads at the camera. Going down in x starts at window column 23,
; going down in y at window row 9.
.macro AIM major, minor, base
    ; t0/t1 = base + minor*24 + major
    lda minor
    asl
    clc
    adc minor                   ; *3 (minor < 24)
    asl
    sta t0
    lda #0
    asl t0
    rol
    asl t0
    rol
    sta t1
    lda t0
    clc
    adc major
    bcc :+
    inc t1
    clc
:   adc #<base
    sta t0
    lda t1
    adc #>base
    sta t1
.endmacro

.macro PATCH label, back
    lda t0
    sec
    sbc #back
    sta label+1
    lda t1
    sbc #0
    sta label+2
.endmacro

.macro PATCHES pp, np, pn, nn
    PATCH pp, 0
    PATCH np, 23
    PATCH pn, 216
    PATCH nn, 239
.endmacro

aim_windows:
    AIM px+1, py+1, MAPN
    PATCHES oct0_a, oct1_a, oct2_a, oct3_a
    PATCHES oct0_b, oct1_b, oct2_b, oct3_b
    AIM py+1, px+1, MAPT
    PATCHES oct4_a, oct6_a, oct5_a, oct7_a
    PATCHES oct4_b, oct6_b, oct5_b, oct7_b
    ; the sector under the camera
    lda t0
    sta jv
    lda t1
    sta jv+1
    ldy #0
    lda (jv),y
    ldx fxp
    stx atx
    ldx fyp
    stx aty
    tay
    ldx #0
    cpy #CUT
    bcc :+
    tya
    ora #$80
    tax
    jsr resolve
:   stx homec
    sty home
    rts

.segment "CODE"
; Y = cut cell -> Y = the sector at atx, aty in it. Keeps X.
resolve:
    stx t0
    lda cbank
    pha
    CODEBANK 91
    jsr point_side
    pla
    sta cbank
    sta $5116
    ldx t0
    rts

.segment "STRIPS"
; The floor pattern looks the same after a quarter turn, so angles fold into one quarter.
floor_axes:
    lda theta
    clc
    adc #32
    pha
    and #63
    lsr
    lsr
    lsr
    ora #$80 | B_FLAT
    sta fbank
    clc
    adc #ANGLES
    sta tbank
    pla
    asl
    rol
    rol
    and #3
    tax
    beq @q0
    dex
    beq @q1
    dex
    beq @q2
    lda fym                     ; u = -y, v = x
    ldx fxp
    jmp @set
@q0:
    lda fxp
    ldx fyp
    jmp @set
@q1:
    lda fyp                     ; u = y, v = -x
    ldx fxm
    jmp @set
@q2:
    lda fxm
    ldx fym
@set:
    lsr
    sta pu
    txa
    lsr
    sta camq
    eor #127
    sta camq+1
    rts

.segment "CODE"
; ---------------------------------------------------------------- one column

column:
    lda thbank
    sta $5114
    ldy col
    tya
    ora #32
    sta colx
    lda (p_m),y
    sta m
    lda (p_lx),y
    sta lx
    lda (p_ly),y
    sta ly
    lda (p_kx),y
    sta kx
    lda (p_ky),y
    sta ky
    lda (p_lu),y
    sta lu
    lda (p_lv),y
    sta lv
    lda (p_oct),y
    cmp octv
    beq :+                      ; most columns look the same way as the one before
    jsr new_octant
:   lda #STEPS_BANK
    sta $5114
    lda home
    sta cur
    lda #160
    sta boty
    lda #ROWEND
    sta botend
    sta floortop,y
    sta exact,y
    lda #ROW0
    sta toprow
    lda #0
    sta topy
    sta bopen
    sta topen
    sta colnew,y
    sta colceil,y
    ldx home
    lda full,x
    eor #FULL
    and #FULL
    sta mixed
    jmp (raycode)

; A = the ray's octant and which way it goes along the floor's v. Keeps Y.
new_octant:
    sta octv
    asl
    sta octn
    ldx #0
    bcc :+
    inx                         ; v runs backward: count it the other way
:   lda camq,x
    sta pw
    txa
    ora #$80 | B_STATES
    sta vbank
    ldx octn
    lda octants,x
    sta raycode
    lda octants+1,x
    sta raycode+1
    lda majbacks,x
    sta majback
    lda majbacks+1,x
    sta minback
    lda fmins,x
    tax
    lda 0,x
    sta fmin
    rts

majbacks:                       ; does the ray go backward on its main axis, and on the other one
    .byte 0, 0, 1, 0, 0, 1, 1, 1, 0, 0, 0, 1, 1, 0, 1, 1
fmins:
    .byte fyp, 0, fyp, 0, fym, 0, fym, 0, fxp, 0, fxm, 0, fxp, 0, fxm, 0

octants:
    .word oct0, oct1, oct2, oct3, oct4, oct5, oct6, oct7

; Ray stepping. A holds the minor-axis fraction, Y the place in the map window. Lives in
; WRAM because the map reads are patched every frame.
.macro OCTANT name, ymaj, negx, negy
    .local ent, lp, mj, mc, mc2, hs, beyond, done, majneg, minneg
    .if ymaj
    majneg = negy
    minneg = negx
    .else
    majneg = negx
    minneg = negy
    .endif
name:
    .if (.not ymaj) && (negx <> negy) || ymaj && (negx = negy)
    lda #$FF
    .else
    lda #0
    .endif
    sta uflip
    lda m
    sta $5205
    .if ymaj
        .if negy
        lda fyp
        .else
        lda fym
        .endif
    .else
        .if negx
        lda fxp
        .else
        lda fxm
        .endif
    .endif
    sta $5206
    eor #$FF
    sta fmaj
    ldy #majneg*23 + minneg*216
    lda $5206
    clc
    .if ymaj
        .if negx
        adc fxm
        .else
        adc fxp
        .endif
    .else
        .if negy
        adc fym
        .else
        adc fyp
        .endif
    .endif
    ldx homec
    bmi hs
    jmp ent
hs: sty my
    jsr home_ray
    bvc :+
    rts
:   ldy #majneg*23 + minneg*216
    jmp ent
lp: clc
    adc m
ent:
    bcs mc
mj:
    .if majneg
    dey
    .else
    iny
    .endif
.ident(.concat(.string(name), "_a")):
    ldx $FFFF,y
    cpx cur
    beq lp

    sta acc
    stx new
    sty my
    eor uflip
    sta uu
    ldx mod24,y
    .if ymaj
        FACE y, majneg, 0
    .else
        FACE x, majneg, 0
    .endif
    jsr event
    bcs done
    ldy my
    lda acc
    jmp lp

mc: sta acc                     ; crossed a minor gridline on the way
    tya
    .if minneg
    sbc #24
    bcc beyond
    .else
    adc #23
    bcs beyond
    .endif
    tay
.ident(.concat(.string(name), "_b")):
    ldx $FFFF,y
    cpx cur
    beq mc2
    stx new
    sty my
    ldx div24,y
    .if ymaj
        FACE x, minneg, 1
    .else
        FACE y, minneg, 1
    .endif
    jsr event
    bcs done
    ldy my
mc2:
    lda acc
    jmp mj
beyond:
    .if ymaj
    lda kx
    .else
    lda ky
    .endif
    sta kface
    lda #0
    sta s
    sta new
    jmp event
done:
    rts
.endmacro

; Scale and slope of the face just crossed. X = gridline counter.
.macro FACE axis, back, minor
    .local ok
    .if .xmatch(axis, x)
        lda lx
        sta la
        clc
        .if back
            .if minor
            adc lxm+14,x
            .else
            adc lxm,x
            .endif
        .else
        adc lxp-1,x
        .endif
    .else
        lda ly
        sta la
        clc
        .if back
            .if minor
            adc lym+14,x
            .else
            adc lym,x
            .endif
        .else
        adc lyp-1,x
        .endif
    .endif
    bcs ok
    lda #0
ok: sta s
    .if .xmatch(axis, x)
    lda kx
    .else
    lda ky
    .endif
    sta kface
    lda #minor
    sta umode
.endmacro

.segment "RAYCODE"
    OCTANT oct0, 0, 0, 0
    OCTANT oct1, 0, 1, 0
    OCTANT oct2, 0, 0, 1
    OCTANT oct3, 0, 1, 1
    OCTANT oct4, 1, 0, 0
    OCTANT oct5, 1, 1, 0
    OCTANT oct6, 1, 0, 1
    OCTANT oct7, 1, 1, 1
.segment "CODE"

; ---------------------------------------------------------------- crossings

; Into cut cell Y: first the sector on this side of its line, then the one past it.
cut_cell:
    ; where the ray was at the cell's near edge, or would have been if it came in from the side
    ldx #0
    lda umode
    beq :+
    lda acc
    sec
    sbc m
    dex
    bne :++
:   lda acc
:   sta near
    stx near+1
    CODEBANK 91
    jsr enter_cut
    CODEBANK DRAW_BANK
    bcs to_event
    lda new
    cmp cur
    beq cut_line
    jsr event
    bcc cut_line
    rts
cut_line:
    lda into
    bmi @missed
    CODEBANK 91
    jsr slant_face
    CODEBANK DRAW_BANK
    jmp event
@missed:
    clc
    rts
to_event:
    jmp event

; A ray that starts in a cut cell. A and carry = where it is across when it leaves; both are kept.
; Overflow set: column finished.
home_ray:
    sta acc
    lda #0
    rol
    pha
    tax
    lda acc
    sec
    sbc m
    sta near
    bcs :+
    dex
:   stx near+1
    CODEBANK 91
    lda homec
    and #$7F
    tay
    jsr meet_home
    CODEBANK DRAW_BANK
    jsr cut_line
    pla
    bcs @done
    lsr
    lda acc
    clv
    rts
@done:
    bit @done-1                 ; an RTS has bit 6 set
    rts

; Entries of the floor and ceiling code, by the ninth bits of `ku` and `kv`
.macro DRAW_FLAT variant
    jsr FLATCODE + variant * 15
    jmp flat_done
.endmacro

; In `floorceil`, whose palette takes up bits 6 and 7
ALONE = 1                       ; the ceiling doesn't mirror the floor
LINED = 2                       ; its last mirrored row may show a line

; Floor rows from X to botend-1 of the floor `lh` below the eye. While nothing else was drawn, a
; ceiling as far over the eye mirrors them, so both are drawn at once, all but one row: its line may
; round to another row than this floor's. Shows other banks, so it can't live in the drawing one.
floor_rows:
    ldy cur
    lda fflat,y
    sta spal
    lda toprow
    .byte $2C                   ; skips the next instruction
lone_rows:                      ; without the ceiling
    lda #0
    sta t0
    ldy lh
    lda fplaces,y
    ora col
    sta fplace
    lda vbank
    sta $5115
    lda botend
    cmp #ROWEND
    bne @early
    lda t0
    cmp #ROW0
    bne @alone
    lda topen
    bne @alone
    ldy cur
    lda full,y                  ; elsewhere, the two have tiles of their own
    bpl @alone
    lda cpal,y
    eor spal
    sta cflip
    txa
    eor #$FF
    clc
    adc #ROW0 + ROWEND
    sta toprow
    jsr keep_floor
    lda cflip
    ora #LINED
    bne mirrored_rows
@alone:
    jsr keep_floor
    lda #ALONE
    sta floorceil,y
    ldy lh
    lda fbank
    bne full_flat
@early:
    sbc #ROWMID                 ; carry is clear
    sta flast
    ldy lh
    lda fbank
    bne early_flat

; Floor rows from X to the end of the view and the ceiling rows that mirror them
both_rows:
    ldy lh
    lda fplaces,y
    ora col
    sta fplace
    lda vbank
    sta $5115
    jsr keep_floor
    lda cflip
mirrored_rows:
    sta floorceil,y
    ldy lh
    lda tbank
    bne full_flat

; For a column that may have to borrow this one's wall. Leaves the column in Y.
keep_floor:
    ldy col
    txa
    sta floortop,y
    lda spal
    sta floorpal,y
    lda lh
    sta floorlh,y
    rts

; Ceiling rows from toprow to rend-1
ceil_rows:
    ldy cur
    lda rpat,y
    and #OUTSIDE
    beq :+
    jmp sky_rows
:   ldx rend
    ldy lh
    lda fplaces,y
    ora col
    sta fplace
    lda vbank
    sta $5115
    lda toprow
    eor #$FF
    sec
    adc #ROWMID - 1
    sta flast
    lda tbank

early_flat:
    sta cbank
    sta $5116
    tya
    clc
    adc lv
    sta kv
    ror fvar
    tya
    clc
    adc lu
    sta ku
    ror fvar
    clc
    DRAW_FLAT 4
full_flat:
    sta cbank
    sta $5116
    tya
    clc
    adc lu
    sta ku
    bcs @u1
    tya
    adc lv
    sta kv
    bcs @v1
    DRAW_FLAT 0
@v1:
    clc
    DRAW_FLAT 1
@u1:
    tya
    clc
    adc lv
    sta kv
    bcs @uv1
    DRAW_FLAT 2
@uv1:
    clc
    DRAW_FLAT 3
flat_done:
    CODEBANK DRAW_BANK
    rts

; A = scale + log height already added: screen y from one of the 512-entry tables.
.macro LOOKUP table
    tay
    bcs :+
    lda table,y
    bcc :++
:   lda table+256,y
:
.endmacro

.segment "DRAW"
    .include "draw.inc"
.segment "CODE"

; ---------------------------------------------------------------- crossings

; The ray moves from sector `cur` into the cell or sector `new` at scale `s`. Carry set: column
; finished.
event:
    ldx cur
    ldy new
    cpy #CUT
    bcc :+
    jmp cut_cell
:   ldy kface
    lda steplo,y
    sta kp
    lda stephi,y
    sta kp+1
    ldy s
    lda distof,y
    sta edist
    cpy #S_FAR
    bcs @near
    jmp last_haze
@near:
    ldy new
    cpy #SOLID
    bcs @wall
    lda ch,y
    cmp fh,y
    bne @open
@wall:                          ; or a shut door
    jmp last_wall
@open:
    lda fid,x
    cmp fid,y
    beq @floor_done
    lda lf,x
    beq @riser
    sta lh
    clc
    adc s
    LOOKUP expf
    sta ny
    clc
    adc #THIN
    cmp boty
    bcs @riser
    lda #0                      ; a plain line
    jsr fill_floor
@riser:
    jsr riser_top
    bcs @floor_done
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_bot
    lda topy
    cmp stepy
    bcc :+
    jmp @closed
:   lda stepy
    sta ny
    lda #NOSING*DISTS
    jsr line_below
    jsr rows_below
    bcs :+
    ldx botend
    jsr side_rows
:   jsr leave_bot
@floor_done:

    ldy new
    ldx cur
    lda cid,x
    cmp cid,y
    beq @ceil_done
    lda lc,x
    beq @lintel
    sta lh
    clc
    adc s
    LOOKUP expc
    sta ny
    cmp #THIN+1
    bcc @lintel
    sbc #THIN
    cmp topy
    beq @lintel
    bcc @lintel
    lda #CEILING*DISTS
    jsr fill_ceil
@lintel:
    jsr lintel_bottom
    bcs @ceil_done
    jsr lintel
@ceil_done:
    ldx new
    stx cur
    lda full,x
    bmi :+
    lda #1
    sta mixed
:
    lda toprow
    cmp botend
    bcs @full
    lda topy
    cmp boty
    bcs @met
    ldy col                     ; what stands beyond this shows only between these heights
    lda VEIL,y
    bne @again
    lda s
    sta VEIL,y
    lda topy
    sta VEIL_TOP,y
    lda boty
    sta VEIL_END,y
    rts
@again:
    lda s
    sta FAR_VEIL,y
    lda topy
    sta FAR_VEIL+VEIL_TOP-VEIL,y
    lda boty
    sta FAR_VEIL+VEIL_END-VEIL,y
    rts
@met:                           ; each is what the other's waiting edge was waiting for
    lda topen
    and bopen
    beq @full
    lda tpal
    sta spal
    jsr resolve_bot
    lda bpal
    sta spal
    jsr resolve_top
    jmp @full
@closed:                        ; it goes up past all that is still open
    jsr resolve_top
    lda botend
    sta rend
    ldx toprow
    cpx rend
    bcs @full
    jsr side_rows
@full:                          ; nothing beyond this shows
    ldy col
    lda s
    sta zbuf,y
    sec
    rts

; Is there a step up into `new` that shows? Carry clear: yes, its top edge is at `stepy`.
riser_top:
    ldx cur
    ldy new
    lda fh,x
    cmp fh,y
    bcs @out
    lda fh,y
    jsr project
    sta stepy
    clc
    adc #THIN
    cmp boty
@out:
    rts

lintel_bottom:
    ldy new
    ldx cur
    lda ch,y
    cmp ch,x
    bcs @out
    jsr project
    cmp #160
    bcc :+
    lda #159
:   sta stepy
    lda topy
    clc
    adc #THIN
    cmp stepy
@out:
    rts

; `uu` = where along the face this column is
.macro FIND_U
    lda umode
    lsr
    bcc :+                      ; else acc / m, for the faces across the ray's lesser axis
    ldy m
    lda acc
    sta $5205
    lda invh,y
    sta $5206
    lda $5205
    sta t0
    lda invl,y
    sta $5206
    lda $5206
    clc
    adc t0
    eor uflip
    sta uu
:
.endmacro

; What hangs down from the ceiling into `new`, to `stepy`: a lintel or a door
lintel:
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_top
    lda stepy
    sta ny
    lda #LINTEL*DISTS
    jsr line_above
    jsr rows_above
    bcs :+
    ldx rfrom
    jsr side_rows
:   jmp leave_top

; Rows X to rend-1 of a step's side, a lintel's, or a door's on its way up: a piece of the wall it
; is styled as, or one color.
side_rows:
    ldy new
    lda rpat,y
    and #STYLED
    bne :+
    lda #C_WALL
    ora spal
    sta exv
    jsr wall_tile
    jmp const_rows
:   lda rpat,y
    and #SATIN
    beq :+
    stx rfrom
    lda spal
    sta wpal
    FIND_U
    lda umode
    sta wmode
    lda #$FF
    sta wcol
    jsr wall_lean
    jsr satin
    ldx rfrom
    jmp const_rows
:   lda toprow
    pha
    lda botend
    pha
    stx toprow
    lda rend
    sta botend
    lda spal
    sta wpal
    FIND_U
    lda umode
    sta wmode
    lda #$FF
    sta wcol
    jsr new_strip
    jsr wall
    pla
    sta botend
    pla
    sta toprow
    rts

last_haze:
    ldy col
    lda #0
    sta zbuf,y
    lda lf,x
    beq @nofloor
    sta lh
    clc
    adc s
    LOOKUP expf
    cmp boty
    bcs @nofloor
    sta ny
    lda #0
    jsr fill_floor
@nofloor:
    lda #0
    sta spal
    jsr resolve_bot
    ldx cur
    lda rpat,x
    and #OUTSIDE
    bne @outside
    lda lc,x
    beq @noceil
    sta lh
    clc
    adc s
    LOOKUP expc
    cmp topy
    beq @noceil
    bcc @noceil
    sta ny
    lda #CEILING*DISTS
    jsr fill_ceil
    jmp @noceil
@outside:                       ; the sky goes down to the horizon, and no line ends it
    lda cpal,x
    sta spal
    jsr resolve_top
    lda botend
    cmp #ROWMID
    bcc :+
    lda #ROWMID
:   sta rend
    cmp toprow
    beq @noceil
    bcc @noceil
    jsr sky_rows
    lda rend
    sta toprow
@noceil:
    lda #0
    sta spal
    jsr resolve_top
    lda #C_MISC
    sta exv
    lda botend
    sta rend
    ldx toprow
    lda #0
    jsr const_rows
    sec
    rts

; Y = the rise of a line at height `at`. Keeps X, clears carry.
.macro RISE_AT at, rise
    lda at
    lsr
    lsr
    tay
    lda (kp),y
    tay
    lda edist
    cmp #FAR_DIST
    bcc :+
    lda gentle,y
    tay
    clc
:   sty rise
.endmacro

; A = first or last row of a line at height `at` with rise Y and set X, page form. Carry must be
; clear, and the last row leaves it clear.
.macro FIRST_ROW at
    lda at
    adc firstadd,y              ; one more than half the rise, for the carry
    sbc reachup,x
    tay
    lda rowof,y
.endmacro
.macro LAST_ROW at
    lda at
    adc lastadd,y
    adc reachdown,x
    tay
    lda rowof,y
.endmacro

; A line across the column that waits for its far side: a set for distance 0 in A. Its rise and rows
.macro WAITING_LINE set, rise, at, first, last
    clc
    adc edist
    tax
    stx set
    lda ny
    sta at
    RISE_AT at, rise
    LAST_ROW at
    sta last
    ldy rise
    FIRST_ROW at
    sta first
.endmacro

; In `rpat`: hung with satin, and for open sectors
SATIN = 2
OUTSIDE = $20
STYLED = $40
WATERY = $80
SMOOTH = 8                      ; steps in scale that two columns of a slant may be apart, 12%

; Z set and A = 0: this wall was hit in the cell the last one was hit in, or next to it.
.macro CELLS_AWAY
    lda my
    sec
    sbc wcell
    beq :++
    cmp #1
    beq :+
    cmp #<-1
    beq :+
    cmp #24
    beq :+
    cmp #<-24
    bne :++
:   lda #0
:
.endmacro

; The rest of the column is the wall `new`: floor and ceiling up to it, then the wall itself. All
; its lines are drawn at once, since both sides are known.
last_wall:
    ldy col
    lda s
    sta zbuf,y
    FIND_U
    lda umode
    bpl :+
    jmp slanted_wall
:   lda topy
    bne @behind
    lda boty
    cmp #160
    bne @behind
    ldx cur
    lda full,x
    cmp #ROOFED
    beq partly_wall
    jmp open_wall
@behind:
    ldx cur                     ; only where floors change color: still a wall like any other
    lda full,x
    bpl partly_wall
    ldy new
    lda rpat,y
    and #SATIN
    bne partly_wall
    lda umode
    sta wmode
    lda mixed
    beq single_wall
; It may still show all of it behind a pool, or over a step.
maybe_whole:
    lda #$FF
    sta wcol
    jsr new_strip
    CODEBANK STRIPS_BANK
    jmp strip_if_whole
single_wall:
    lda #$FF
    sta wcol
    jsr new_strip
    jmp to_strip

partly_wall:
    lda umode
    sta wmode
    jsr new_strip
partly_known:
    ldx new
    lda rpal,x
    sta wpal
    ldx cur
    lda lf,x
    beq @nofloor
    sta lh
    clc
    adc s
    LOOKUP expf
    cmp boty
    bcc @floor
@nofloor:
    lda bopen
    beq :+
    lda wpal
    sta spal
    jsr resolve_bot
:   jmp @ceil
@floor:
    sta ny
    lda fpal,x
    sta spal
    lda bopen
    beq :+
    jsr resolve_bot
:   lda ny
    sta ey
    RISE_AT ny, erise
    lda #BASE*DISTS
    adc edist
    sta eset
    tax
    lda ny                      ; its trim is all above the line
    adc lastadd,y
    sta t0
    FIRST_ROW ny
    sta elo
    ldy t0
    ldx rowof,y
    inx
    cpx toprow
    bcs :+
    ldx toprow
:   cpx botend
    bcs :+
    stx lim
    jsr floor_rows
    lda lim
    sta botend
:   ldx elo
    cpx toprow
    bcs :+
    ldx toprow
:   lda botend
    sta lim
    cpx lim
    bcs @ceil
    stx botend
    lda wpal
    sta epa
    lda spal
    and #$C0
    sta epb
    jsr edge_rows

@ceil:
    ldx cur
    lda full,x
    cmp #ROOFED
    bcc exact_ceil
    ldy new
    lda rpat,y
    and #SATIN
    bne exact_ceil
    lda toprow
    cmp botend
    bcs exact_ceil
    jmp roofed_wall
exact_ceil:
    ldx cur
    lda lc,x
    beq @noceil
    sta lh
    clc
    adc s
    LOOKUP expc
    cmp topy
    beq @noceil
    bcs @ceiling
@noceil:
    lda topen
    beq :+
    lda wpal
    sta spal
    jsr resolve_top
:   jmp @wall
@ceiling:
    sta ny
    lda cpal,x
    sta spal
    lda topen
    beq :+
    jsr resolve_top
:   lda ny
    sta ey
    RISE_AT ny, erise
    lda #MOLDING*DISTS
    adc edist
    sta eset
    tax
    lda ny                      ; all of this trim is below the line
    adc firstadd,y
    sta t0
    LAST_ROW ny
    sta ehi
    ldy t0
    lda rowof-1,y
    cmp botend
    bcc :+
    lda botend
:   sta rend
    cmp toprow
    beq :+
    bcc :+
    jsr ceil_rows
    lda rend
    sta toprow
:   ldx ehi
    inx
    cpx botend
    bcc :+
    ldx botend
:   stx lim
    ldx toprow
    cpx lim
    bcs @wall
    lda lim
    sta toprow
    lda spal
    sta epa
    lda wpal
    sta epb
    jsr edge_rows
@wall:
    lda toprow
    cmp botend
    bcs :+
    jsr wall
    jmp remember_part
:   rts

slanted_wall:
    ldx cur
    lda full,x
    bpl @partly
    ldy new
    lda rpat,y
    and #SATIN
    beq :++
@partly:
    jmp partly_wall
@behind:
    lda mixed
    beq :+
    jmp maybe_whole
:   jmp single_wall
:   lda wmode
    ldx umode
    stx wmode
    ldx topy
    bne @behind
    ldx boty
    cpx #160
    bne @behind
    ; The same slant as two columns back, hit nearby? Then the column between them is halfway.
    tax
    bpl @new
    lda col
    clc
    adc #2
    cmp wcol
    bne @new
    lda wturn
    cmp wslant
    bne @new
    lda new
    cmp wnew
    bne @new
    lda cur
    cmp wcur
    bne @new
    lda octv
    cmp woct
    bne @new
    lda s
    sec
    sbc wscale
    clc
    adc #SMOOTH
    cmp #2*SMOOTH+1
    bcs @new
    lda my                      ; hit in the cell it was hit in there, or in one around it
    sec
    sbc wcell
    clc
    adc #25
    cmp #51
    bcs @new
    tay
    lda beside,y
    beq @new
    lda #0
    sta again
    lda s
    clc
    adc wscale
    ror
    sta smid
    lda wplace
    sec
    sbc uu
    lsr
    clc
    adc uu
    sta umid
    jmp @keep
@new:
    lda wturn
    sta wslant
    lda new
    sta wnew
    lda cur
    sta wcur
    lda octv
    sta woct
    jsr new_strip
@keep:
    lda s
    sta wscale
    lda uu
    sta wplace
    lda my
    sta wcell
    lda col
    sta wcol
    jmp open_strip

beside:
    .byte 1, 1, 1
    .res 21
    .byte 1, 1, 1
    .res 21
    .byte 1, 1, 1

; A wall with nothing in front of it. When the column two back shows the same one, much of what was
; worked out there still holds, and the column between them needs no ray.
open_wall:
    lda s
    sec
    sbc la
    tax                         ; log of the wall's distance
    lda col
    clc
    adc #2
    cmp wcol
    bne @other
    cpx wlog
    bne @other
    lda new
    cmp wnew
    bne @other
    lda cur
    cmp wcur
    bne @other
    lda octv
    cmp woct
    bne @other
    lda umode
    cmp wmode
    bne @other
    ; Unless it was hit in the same cell or the next one, there could be a gap between them.
    CELLS_AWAY
    bne :+
    sta again
:   lda my
    sta wcell
    lda col
    sta wcol
    lda wfull
    bpl :+
    jmp open_strip
:   lda edist
    cmp wdist
    bne @measure
    jmp exact_wall
@other:
    stx wlog
    lda new
    sta wnew
    lda cur
    sta wcur
    lda octv
    sta woct
    lda umode
    sta wmode
    lda my
    sta wcell
    lda col
    sta wcol
    jsr new_strip
    ldy new
    lda rpat,y
    and #SATIN
    eor #SATIN
    beq :+                      ; satin isn't in the tables
    ldx cur
    lda full,x
:   sta wfull
    bpl @measure
    jmp open_strip
@measure:
    lda edist
    sta wdist
    ldx new
    lda rpal,x
    sta wpal
    lda s
    lsr
    lsr
    lsr
    lsr
    ldy kface
    ora leanof,y
    tay
    lda gradeof,y
    sta wgrade
    lda #$FF                    ; no line of it seen yet
    sta wrise
    sta wrise+1
    sta wrise+2
    jmp exact_wall

; What the tables need to know about a wall: `wdp`, `wstyle`, `wfloor`, `wceil`, and `wown`
new_strip:
    ldx new
    jsr wall_colors
    ldx cur
    eor fpal,x
    sta wfloor
    lda cpal,x
    eor wtint
    sta wceil
wall_lean:
    lda wmode
    bmi @slanted
    lda octn                    ; which way the wall runs
    cmp #8
    lda #0
    rol
    eor wmode
    tax
    lda leanlo,x
    sta wdp
    lda leanhi,x
    sta wdp+1
    rts
@slanted:
    lda wturn
; Leans of walls that the view is turned to by angle A
lean_page:
    and #127
    lsr
    ror wdp                     ; angle * 32
    lsr
    ror wdp
    lsr
    ror wdp
    ora #$80
    sta wdp+1
    lda wdp
    and #$E0
    sta wdp
    rts

; Design and colors of wall X. Leaves `wtint` in A.
wall_colors:
    lda rpat,x
    and #1
    sta wstyle
    tay
    lda ownpal,y
    sta wown
    eor rpal,x                  ; other colors than its own? Then everything it has is turned
    sta wtint
    rts
ownpal:
    .byte OWN0, OWN1

open_strip:
    ldx col
    REMEMBER
    lda #0
    sta colto,x
to_strip:
    CODEBANK STRIPS_BANK
    jmp strip_wall

; The same, with all that known already
exact_wall:
    ldx cur
    lda lf,x
    beq @nofloor
    sta lh
    clc
    adc s
    LOOKUP expf
    cmp #160
    bcs @nofloor
    sta ey
    lda fpal,x
    sta spal
    ldx #0
    lda wrise
    bpl :+
    jsr new_line
:   lda ey
    clc
    adc wlast
    tay
    ldx rowof,y
    inx
    stx lim
    cpx #ROWEND
    bcs :+
    jsr floor_rows
:   lda ey
    clc
    adc wfirst
    tay
    ldx rowof,y
    stx botend
    lda wrise
    sta erise
    lda #BASE*DISTS
    clc
    adc wdist
    sta eset
    lda wpal
    sta epa
    lda spal
    and #$C0
    sta epb
    jsr edge_rows
@nofloor:

    ldx cur
    lda lc,x
    beq @noceil
    sta lh
    clc
    adc s
    LOOKUP expc
    beq @noceil
    sta ey
    lda cpal,x
    sta spal
    ldx #1
    lda wrise+1
    bpl :+
    jsr new_line
:   lda ey
    clc
    adc wfirst+1
    tay
    lda rowof,y
    cmp botend
    bcc :+
    lda botend
:   sta rend
    cmp toprow
    beq :+
    bcc :+
    jsr ceil_rows
:   lda ey
    clc
    adc wlast+1
    tay
    ldx rowof,y
    inx
    cpx botend
    bcc :+
    ldx botend
:   stx lim
    stx toprow
    ldx rend
    cpx lim
    bcs @noceil
    lda wrise+1
    sta erise
    lda #MOLDING*DISTS
    clc
    adc wdist
    sta eset
    lda spal
    sta epa
    lda wpal
    sta epb
    jsr edge_rows
@noceil:
    lda toprow
    cmp botend
    bcs :+
    ldy new
    lda rpat,y
    and #SATIN
    beq :+
    jmp satin_wall
:   ldx s
    lda levelof,x
    ora wgrade
    jmp wall_parts
:   rts

; Line X of this wall is on the screen for the first time, at `ey`: its rise, and what to add to a
; height for its first and last row
new_line:
    lda ey
    lsr
    lsr
    tay
    lda (kp),y
    tay
    lda wdist
    cmp #FAR_DIST
    bcc :+
    lda gentle,y
    tay
:   sty wrise,x
    lda linesets,x
    clc
    adc wdist
    stx t1
    tax
    lda lastadd,y
    adc reachdown,x             ; carry is clear
    sta t0
    lda firstadd,y
    sbc reachup,x               ; the table has one more, for this carry
    ldx t1
    sta wfirst,x
    lda t0
    sta wlast,x
    rts
; All sets of one of those reach equally far.
linesets:
    .byte BASE*DISTS, MOLDING*DISTS

; The column to the right of `col`, between two that show the same wall
between:
    inc col
    lda thbank
    sta $5114
    ldy col
    tya
    ora #32
    sta colx
    lda (p_lu),y
    sta lu
    lda (p_lv),y
    sta lv
    bit wmode
    bpl :+
    jmp @halfway
:   lda (p_m),y
    sta m
    sta $5205
    lda octn
    cmp #8
    lda #0
    rol
    eor wmode                   ; which of its axes the wall is across
    bne @y
    lda (p_lx),y
    bcc @set                    ; always: nothing carried
@y:
    lda (p_ly),y
@set:
    sta la
    clc
    adc wlog
    sta s
    lda #STEPS_BANK
    sta $5114
    lda #ROWEND
    sta botend
    lda #ROW0
    sta toprow
    ldy col
    sta exact,y
    lda s
    sta zbuf,y
    sta done,y
    ldy my
    lda wmode
    bne @minor
    ; on the main axis: fraction + m * (distance to the first gridline + lines beyond it)
    lda mod24,y
    ldx majback
    beq :+
    eor #$FF
    clc
    adc #24                     ; the window starts at column 23 then
:   tax
    dex
    lda fmaj
    eor #$FF
    sta $5206
    lda $5206
    clc
    adc fmin
    stx $5206
    clc
    adc $5205
    jmp @flip
@minor:
    ; the other one: distance / m
    lda div24,y
    ldx minback
    beq :+
    eor #$FF
    clc
    adc #10                     ; it starts at row 9
:   tax
    dex
    lda #0
    sec
    sbc fmin
    bcc :+
    inx
:   sta $5205
    ldy m
    lda invl,y
    sta $5206
    lda $5206
    sta t0
    lda invh,y
    sta $5206
    lda $5205
    clc
    adc t0
    sta t0
    stx $5205
    lda invl,y
    sta $5206
    lda $5205
    clc
    adc t0
    clc
    adc fmaj
    eor #$FF
@flip:
    eor uflip
    sta uu
    jsr @draw
@drawn:
    dec left
    dec col
    rts
@halfway:                       ; along a slant
    lda #STEPS_BANK
    sta $5114
    lda #ROWEND
    sta botend
    lda #ROW0
    sta toprow
    sta exact,y
    sta done,y
    lda umid
    sta uu
    lda smid
    sta s
    sta zbuf,y
    jsr to_strip
    jmp @drawn
@draw:
    lda wfull
    bpl :+
    jmp to_strip
:   jmp exact_wall

; The open rows show the wall and the ceiling over it, as the tables have them. Only the wall's foot
; is at another height.
roofed_wall:
    jsr wall_tile
    sta tile
    lda wceil
    sta wabove
    lda wown
    sta wbelow
    CODEBANK STRIPS_BANK
    jsr strip_part
    CODEBANK DRAW_BANK
    lda #STEPS_BANK
    sta $5114
    lda topen
    beq :+
    lda thi
    cmp rfrom
    bcc :+
    jmp exact_ceil              ; a line is in the way
:   lda topy
    bne :+
    ldx col
    lda rfrom
    sta colceil,x
:   ldx cur
    lda lc,x
    sta lh
    lda cpal,x
    sta spal
    jsr resolve_top
    lda rfrom
    sta rend
    cmp toprow
    beq :+
    bcc :+
    jsr ceil_rows
    lda rfrom
    sta toprow
:   lda #C_WALL
    ora wpal
    sta exv
    jsr below_strip

; For the columns beside this one: rows rfrom to rto-1 show this wall. Leaves carry set.
remember_part:
    lda rfrom
    cmp rto
    beq :+
    ldx col
    sta colfrom,x
    lda rto
    sta colto,x
    lda wabove
    sta colabove,x
    lda wbelow
    sta colbelow,x
    REMEMBER
    sec
:   rts

; Its plain tile, by haze. Keeps X.
wall_tile:
    lda s
    lsr
    lsr
    lsr
    lsr
    ldy kface
    ora leanof,y
    tay
    lda gradeof,y
    ldy s
    ora levelof,y
    rts

; The open rows show satin.
satin_wall:
    jsr satin
    ldx botend
    stx rend
    ldx toprow
    jsr const_rows
    lda #0                      ; nothing the columns beside this one could use
    sta rfrom
    sta rto
    sec
    rts

; The open rows show the wall. Leaves carry set.
wall:
    ldy new
    lda rpat,y
    and #SATIN
    bne satin_wall
    jsr wall_tile
; The same with its plain tile in A. That one shows where the tables end: higher up than they know,
; or lower.
wall_parts:
    sta tile
    lda #C_WALL
    ora wpal
    sta exv
    lda s
    cmp #S_PLAIN
    bcs :+
    lda botend                  ; too far away for pictures
    sta rend
    ldx toprow
    lda tile
    jsr const_rows
    sec
    rts
:   lda wown
    sta wabove
    sta wbelow
    CODEBANK STRIPS_BANK
    jsr strip_part
    CODEBANK DRAW_BANK
    lda #STEPS_BANK
    sta $5114
    lda rfrom
    cmp toprow
    beq :+
    sta rend
    ldx toprow
    lda tile
    jsr const_rows
:
below_strip:
    ldx rto
    cpx botend
    bcs @done
    lda botend
    sta rend
    lda tile
    jsr const_rows
@done:
    sec
    rts

; A = height -> A = screen y at scale s
project:
    sta t0
    lda eye
    sec
    sbc t0
    beq @up
    bcc @up
    tay
    lda logt,y
    clc
    adc s
    LOOKUP expf
    rts
@up:
    eor #$FF
    clc
    adc #1
    tay
    lda logt,y
    clc
    adc s
    LOOKUP expc
    rts

; ---------------------------------------------------------------- lines across a column

; The rows of a line that is drawn now, X..lim-1: its set, rise, and height, and the palettes above and
; below it. Ends the routine it is in.
.macro EDGE_ROWS set, rise, at, above, below
    .local low, high, draw, row, done
    ldy at
    lda splitof,y
    sta split
    ldy set
    cpx #ROWMID
    bcs low
    lda lim
    cmp #ROWMID+1
    bcc high
    pha                         ; each half of the screen has its own tiles
    lda #ROWMID
    sta lim
    clc
    jsr high
    pla
    sta lim
    ldx #ROWMID
    ldy set
    sec
low:
    lda lowbank,y
    sta $5115
    lda lowchr,y
    sta echr
    lda lowpage,y               ; one less than the page, for the carry
    bne draw
high:
    lda highbank,y
    sta $5115
    lda highchr,y
    sta echr
    lda highpage,y
draw:
    ldy rise
    adc risepage,y
    sta ep+1
    lda at
    adc riseat,y                ; carry is clear
    clc
    adc rowneg-ROW0,x
    tay
row:
    stx rp+1
    lda (ep),y
    sty idx
    ldy col
    sta (rp),y
    ldy colx
    lda below
    cpx split
    bcs :+
    lda above
:   ora echr
    sta (rp),y
    inx
    cpx lim
    bcs done
    lda idx
    sbc #7                      ; carry is clear
    tay
    bcs row
done:
    rts
.endmacro

; Open rows below the line just set up: botend becomes the first, rend their end. Carry set: none.
rows_below:
    ldx ehi
    inx
    cpx toprow
    bcs :+
    ldx toprow
:   lda botend
    sta rend
    cpx botend
    bcs :+
    stx botend
:   rts

; Open rows above it: from rfrom to rend, and toprow moves past them. Carry set: none.
rows_above:
    lda elo
    cmp botend
    bcc :+
    lda botend
:   sta rend
    ldx toprow
    stx rfrom
    cpx rend
    bcs :+
    sta toprow
:   rts

.segment "DRAW"

; A line at `ny`, seen from above or from below. A = its set for distance 0.
line_below:
    WAITING_LINE bset, brise, boty, blo, ehi
    rts
line_above:
    WAITING_LINE tset, trise, topy, elo, thi
    rts

; Floor of sector X from the open bottom up to a new line at `ny`. lh = its log height, A = the
; line's set for distance 0.
fill_floor:
    pha
    lda fpal,x
    sta spal
    jsr resolve_bot
    pla
    WAITING_LINE bset, brise, boty, blo, ehi
    ldx ehi
    inx
    cpx toprow
    bcs :+
    ldx toprow
:   cpx botend
    bcs leave_bot
    stx rend
    jsr floor_rows
    lda rend
    sta botend
; The line waits for whatever turns out to be above it.
leave_bot:
    lda spal
    and #$C0
    sta bpal
    lda #1
    sta bopen
    rts

fill_ceil:
    pha
    lda cpal,x
    sta spal
    jsr resolve_top
    pla
    WAITING_LINE tset, trise, topy, elo, thi
    lda elo
    cmp botend
    bcc :+
    lda botend
:   sta rend
    ldx toprow
    cpx rend
    bcs leave_top
    jsr ceil_rows
    lda rend
    sta toprow
leave_top:
    lda spal
    sta tpal
    lda #1
    sta topen
    rts

; The waiting lines meet what is drawn next, whose palette is spal.
resolve_bot:
    lda bopen
    beq no_bot
    lda #0
    sta bopen
    ldx blo
    cpx toprow
    bcs :+
    ldx toprow
:   lda botend
    sta lim
    cpx botend
    bcc :+
no_bot:
    rts
:   stx botend
    EDGE_ROWS bset, brise, boty, spal, bpal

resolve_top:
    lda topen
    beq no_top
    lda #0
    sta topen
    lda thi
    cmp botend
    bcs :+
    adc #1
    bcc :++
:   lda botend
:   sta lim
    ldx toprow
    cpx lim
    bcc :+
no_top:
    rts
:   sta toprow
    EDGE_ROWS tset, trise, topy, tpal, spal

; Rows X..lim-1 of the line `eset` at screen y `ey`. epa and epb: palettes above and below it.
edge_rows:
    EDGE_ROWS eset, erise, ey, epa, epb

; ---------------------------------------------------------------- walls

.segment "DRAW"

; The one tile a column of satin takes, in A. Sets `exv`.
satin:
    lda #$80 | B_LEANS
    sta $5114
    lda wdp
    sta jv
    lda wdp+1
    ora #$10
    sta jv+1
    lda #$80 | (B_FOLDS + 1)
    sta $5115
    ldy col
    ldx s
    txa
    eor #$FF
    clc
    adc (jv),y                  ; how wide a pixel is there
    bcc :+
    lda #$FF
:   lsr
    lsr
    ora $A000,x                 ; how hazy
    tay
    cpx #FOLD_HAZY
    bcs @near
    lda $A400,y
    sta jv
    lda $A500,y
    sta jv+1
    lda $A600,y
    bcc @both
@near:
    lda $A100,y
    sta jv
    lda $A200,y
    sta jv+1
    lda $A300,y
@both:
    ora wpal
    sta exv
    lda #$80 | B_FOLDS
    sta $5114
    lda uu
    lsr
    and #63
    tay
    lda (jv),y
    ldy #STEPS_BANK
    sty $5114
    rts

; Rows toprow to rend-1 show the sky.
sky_rows:
    lda #$80 | B_SKY
    sta $5114
    lda theta
    and #63
    tay
    lda skyfirst,y
    clc
    adc col
    tax
    lda skyphase,y
    adc skywrap,x               ; carry is clear
    tay
    ldx toprow
    lda skyrow_lo-ROW0,x
    sta jv
    lda skyrow_hi-ROW0,x
    sta jv+1
    ldx col
    jmp (jv)
    .repeat ROWMID - ROW0, r
.ident(.sprintf("skyrow%d", r)):
    lda $8000 + r*256,y
    sta 256*(ROW0 + r),x
    lda $8000 + (ROWMID - ROW0 + r)*256,y
    sta 256*(ROW0 + r) + 32,x
    lda #ROW0 + r + 1
    cmp rend
    bcs .ident(.sprintf("skyend%d", r / 5))
    .if r .mod 5 = 4
    .if r < 9
    bcc :+
    .endif
.ident(.sprintf("skyend%d", r / 5)):
    lda #STEPS_BANK
    sta $5114
    rts
:
    .endif
    .endrepeat
skyrow_lo:
    .repeat ROWMID - ROW0, r
    .byte <.ident(.sprintf("skyrow%d", r))
    .endrepeat
skyrow_hi:
    .repeat ROWMID - ROW0, r
    .byte >.ident(.sprintf("skyrow%d", r))
    .endrepeat

; One tile (A) from row X to rend-1.
const_rows:
    sta wtile
    cpx rend
    bcs @done
    cpx #ROWMID
    bcs @lower
    lda rend
    cmp #ROWMID+1
    bcs @both
    adc upper-ROW0,x
    tay
@upper:
    lda constt_lo,y
    sta jv
    lda constt_hi,y
    sta jv+1
    ldx col
    lda wtile
    jmp (jv)
@both:
    ldy toend-ROW0,x
    jsr @upper
    ldx #ROWMID
@lower:
    lda lower-ROW0,x
    clc
    adc rend
    tay
    lda constb_lo,y
    sta jv
    lda constb_hi,y
    sta jv+1
    ldx col
    lda wtile
    jmp (jv)
@done:
    rts
.segment "CODE"
