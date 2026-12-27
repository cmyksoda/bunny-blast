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
    ; Then the ones where a borrowed wall would show: next to a seam, a stripe's edge or a heart, or
    ; between walls that aren't equally far away.
    lda #0
    sta nflat
    ldx #COLUMNS_ODD-1
@odd:
    stx odd
    ldy odds,x
    lda done,y
    bne @drawn
    lda marks-1,y
    ora marks+1,y
    bne @steep
    lda zbuf+1,y
    sec
    sbc zbuf-1,y
    bcs :+
    eor #$FF
    adc #1
:   cmp #STEEP
    bcs @steep
    ldx nflat                   ; the others can wait
    tya
    sta flats,x
    inc nflat
    bne @next
@drawn:
    lda #0
    sta done,y
    beq @next
@steep:
    sty col
    jsr odd_column
@next:
    ldx odd
    dex
    bpl @odd
    ldx #0
@rest:
    cpx nflat
    beq @done
    stx odd
    lda flats,x
    sta col
    jsr odd_column
    ldx odd
    inx
    bne @rest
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

STEEP = 4                       ; difference in scale, about 6% of the distance
; From the left and right edges inward. The last one is drawn first.
odds:
    .byte 3, 29, 5, 27, 7, 25, 9, 23, 11, 21, 13, 19, 15, 17
COLUMNS_ODD = * - odds
.assert COLUMNS_ODD * 2 = COL_LAST - COL_FIRST + 1, error

; The column `col`, or in a busy view that is running late, the wall of the one to its left with a
; floor of its own. X = ticks for `late_column`.
odd_column:
    dec left
    lda ready                   ; the last picture still waits its turn: plenty of time
    ora frozen
    bne @full
    lda nfound                  ; sprites come last, and a crowd of them needs a while
    cmp #CROWD
    lda ticks
    adc #0
@past:
    cmp #TICKS*3-1
    bcc :+
    sbc #TICKS                  ; too late for this video frame, so there is another one to fill
    bcs @past
:   tax
    lda left
    cmp hurry,x
    .ifndef PATIENT             ; to measure what whole pictures take
    bcs late_column
    .endif
@full:
    lda #0
    sta wcol
    jmp column

late_column:
    ldy col
    lda #0
    sta exact,y
    lda zbuf-1,y
    sta zbuf,y
    cpx #LAST_TICK              ; about to miss the video frame: borrow the floor as well
    ldx #ROWEND
    bcs :+
    ldx floortop-1,y
:   stx lim
    lda copies_lo-ROW0,x
    sta jv
    lda copies_hi-ROW0,x
    sta jv+1
    ldx col
    jsr @copy
    ldx lim
    cpx #ROWEND
    bcs @done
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
    jsr new_octant
:   lda #STEPS_BANK
    sta $5114
    lda floorlh-1,y
    sta lh
    lda floorpal-1,y
    sta spal
    lda #ROWEND
    sta botend
    ldx lim
    jmp floor_rows
@copy:
    jmp (jv)
@done:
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

; Log height of the eye above every floor and below every ceiling.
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
    lda ch,y
    sec
    sbc fh,y
    cmp #96
    bne :+
    lda eye
    sbc fh,y
    cmp #41
    bne :+
    inx
:   txa
    sta full,y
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
    pha
    and #127
    sta camu
    pla
    lsr
    sta camw
    txa
    and #127
    sta camq
    eor #127
    sta camq+1
    txa
    lsr
    sta camz
    eor #127
    sta camz+1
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
    sta marks,y
    ldx home
    lda full,x
    eor #1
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
    sta camv
    lda camz,x
    sta camx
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
hs: jsr home_ray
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

; Floor rows from X to botend-1 of the floor `lh` below the eye. Shows other banks meanwhile, so it
; can't live in the drawing bank.
floor_rows:
    ldy lh
    lda fplaces,y
    ora col
    sta fplace
    lda vbank
    sta $5115
    lda botend
    cmp #ROWEND
    bne @early
    ldy col                     ; for a column that may have to borrow this one's wall
    txa
    sta floortop,y
    lda spal
    sta floorpal,y
    lda lh
    sta floorlh,y
    tay
    lda fbank
    bne full_flat
@early:
    sbc #ROWMID                 ; carry is clear
    sta flast
    lda fbank
    bne early_flat

; Ceiling rows from toprow to rend-1
ceil_rows:
    ldx rend
    ldy lh
    lda cplaces,y
    ora col
    sta fplace
    lda vbank
    eor #B_STATES ^ (B_STATES + 2)
    sta $5115
    lda toprow
    cmp #ROW0
    bne @early
    lda tbank
    bne full_flat
@early:
    eor #$FF                    ; ROWMID - 1 - toprow, with carry set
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
    bcc @open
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
    lda stepy
    sta ny
    lda #NOSING*DISTS
    jsr line
    jsr rows_below
    bcs :+
    jsr step_tile
    ldx botend
    jsr const_rows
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
    bne :+
    sta mixed                   ; see the `inc`
    inc mixed
:
    lda toprow
    cmp botend
    bcs @out
    lda topy
    cmp boty
    bcs @met
@out:
    rts
@met:                           ; each is what the other's waiting edge was waiting for
    lda topen
    and bopen
    beq @done
    lda tpal
    sta spal
    jsr resolve_bot
    lda bpal
    sta spal
    jsr resolve_top
@done:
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

; What hangs down from the ceiling into `new`, to `stepy`: a lintel, or a door with hearts on it.
lintel:
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_top
    lda stepy
    sta ny
    lda #LINTEL*DISTS
    jsr line
    jsr rows_above
    bcs @leave
    jsr step_tile
    ldx rfrom
    ldy new
    pha
    lda rpat,y
    bne @step
    ldy cur
    lda ch,y
    ldy new
    sec
    sbc ch,y
    cmp #TALL
    bcs @door
@step:
    pla
    jsr const_rows
@leave:
    jmp leave_top
@door:
    jsr find_heart
    lda exv
    clc
    adc #W_SEAMS - W_STRIPES
    sta exv
    pla
    eor wstate
    ldx rfrom
    jsr const_rows
    lda hsize
    bmi @leave
    ldy hdx
    iny
    beq @leave
    ldx cur
    lda ch,x
    sec
    sbc #BORDER
    jsr border
    jmp leave_top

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

; Y = the rise of a line at `ny`. Keeps X, clears carry.
.macro RISE_AT
    lda ny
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
:   sty erise
.endmacro

; A = first or last row of a line at `ny` with rise Y and set X, page form. Carry must be clear, and
; the last row leaves it clear.
.macro FIRST_ROW
    lda ny
    adc firstadd,y              ; one more than half the rise, for the carry
    sbc reachup,x
    tay
    lda rowof,y
.endmacro
.macro LAST_ROW
    lda ny
    adc lastadd,y
    adc reachdown,x
    tay
    lda rowof,y
.endmacro

; jv = this face's part of the wall tables. Y = its class, which stays.
.macro WALL_TABLES
    lda sidepage,y
    sta jv+1
    lda sidelo,y
    sta jv
.endmacro

; Size of the hearts here and where the nearest one is, from the boards' bank. hsize negative: too
; far away for any
.macro FIND_HEART
    ldy s
    lda heartof,y
    sta hsize
    bmi :+
    lda jv+1
    ora #$10
    sta jv+1
    lda uu
    and #127
    tay
    lda (jv),y
    sta hdx
:
.endmacro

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

; Y = class of the face's scale across the screen
.macro FIND_SIDE
    lda s
    clc
    adc la
    bcs :+
    lda #0
:   lsr
    lsr
    tay
.endmacro

; The rest of the column is the wall `new`: floor and ceiling up to it, then the wall itself. All
; its lines are drawn at once, since both sides are known.
last_wall:
    ldy col
    lda s
    sta zbuf,y
    FIND_U
    lda umode
    bmi @partly                 ; slanted ones are on their own
    lda topy
    bne @behind
    lda boty
    cmp #160
    bne @behind
    jmp open_wall
@behind:
    ldx cur                     ; only where floors change color: still a wall like any other
    lda full,x
    beq @partly
    lda mixed
    bne @partly
    lda umode
    sta wmode
    lda #$FF
    sta wcol
    sta wfull
    jmp new_strip
@partly:
    ldx new
    lda rpal,x
    sta wpal
    FIND_SIDE
    WALL_TABLES
    lda rpat,x
    sta style
    beq @boards
    lda stripesbank,y
    sta $5114
    lda uu
    and #127
    tay
    lda (jv),y
    sta wstate
    and #7
    ldx col
    sta marks,x
    lda jv+1
    ora #$10
    sta jv+1
    lda (jv),y
    clc
    adc edist
    adc #MOLDING_STRIPES*DISTS
    sta moldset
    adc #(RAIL_STRIPES-MOLDING_STRIPES)*DISTS
    sta railset
    lda #BASE_PLAIN*DISTS
    adc edist
    sta baseset
    jmp @sets
@boards:
    lda boardsbank,y
    sta $5114
    lda uu
    and #63
    tay
    lda (jv),y
    sta wstate
    tya
    ora #64
    tay
    lda (jv),y
    ldx col
    sta marks,x
    clc
    adc edist
    adc #BASE_BOARDS*DISTS
    sta baseset
    adc #(RAIL_BOARDS-BASE_BOARDS)*DISTS
    sta railset
    lda #MOLDING_PLAIN*DISTS
    adc edist
    sta moldset
    FIND_HEART
@sets:
    lda #STEPS_BANK
    sta $5114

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
    RISE_AT
    ldx baseset
    stx eset
    lda ny                      ; its trim is all above the line
    adc lastadd,y
    sta t0
    FIRST_ROW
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
    sta epb
    jsr edge_rows

@ceil:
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
    RISE_AT
    ldx moldset
    stx eset
    lda ny                      ; all of this trim is below the line
    adc firstadd,y
    sta t0
    LAST_ROW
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
    jmp wall
:   rts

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
    lda my
    tay
    sec
    sbc wcell
    sty wcell
    beq @again
    cmp #1
    beq @again
    cmp #<-1
    beq @again
    cmp #24
    beq @again
    cmp #<-24
    bne @apart
@again:
    lda #0
    sta again
@apart:
    lda col
    sta wcol
    lda wfull
    beq :+
    jmp to_strip
:   lda edist
    cmp wdist
    bne @measure
    jmp shared_wall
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
    ldx cur
    lda full,x
    sta wfull
    beq @measure
    jmp new_strip
@measure:
    lda edist
    sta wdist
    ldx new
    lda rpal,x
    sta wpal
    lda rpat,x
    sta style
    lda s
    lsr
    lsr
    lsr
    lsr
    ldy kface
    ora leanof,y
    tay
    lda gradeof,y
    ora wpal
    sta wgrade
    lda #$FF                    ; no line of it seen yet
    sta wrise
    sta wrise+1
    sta wrise+2
    jmp shared_wall
new_strip:
    ldx new
    lda rpat,x
    sta wstyle
    lda octn                    ; which way the wall runs
    cmp #8
    lda #0
    rol
    eor wmode
    lsr
    lda theta
    bcc :+
    adc #63
:   and #127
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
to_strip:
    CODEBANK STRIPS_BANK
    jmp strip_wall
; The same, with all that known already
shared_wall:
    lda wfull
    bne to_strip
    FIND_SIDE
    WALL_TABLES
    ldx s
    lda levelof,x
    sta tile
    lda wgrade
    sta exup
    sta exlow
    lda style
    beq @boards
    lda stripesbank,y
    sta $5114
    lda uu
    and #127
    tay
    lda (jv),y
    sta wstate
    ldx tile
    stx tilelow
    and #15
    eor tile
    sta tile
    lda wstate
    and #7
    ldx col
    sta marks,x
    lda wstate
    cmp #16
    bcc :+
    lda exup
    adc #W_NARROW - W_STRIPES - 1
    sta exup
:   lda jv+1
    ora #$10
    sta jv+1
    lda (jv),y
    clc
    adc wdist
    adc #MOLDING_STRIPES*DISTS
    sta moldset
    adc #(RAIL_STRIPES-MOLDING_STRIPES)*DISTS
    sta railset
    lda #BASE_PLAIN*DISTS
    adc wdist
    sta baseset
    jmp @lines
@boards:
    lda exup
    sec
    sbc #W_STRIPES - W_BOARDS
    sta exlow
    adc #W_SEAMS - W_BOARDS - 1
    sta exup
    lda boardsbank,y
    sta $5114
    lda uu
    and #63
    tay
    lda (jv),y
    eor tile
    sta tile
    sta tilelow
    tya
    ora #64
    tay
    lda (jv),y
    ldx col
    sta marks,x
    clc
    adc wdist
    adc #BASE_BOARDS*DISTS
    sta baseset
    adc #(RAIL_BOARDS-BASE_BOARDS)*DISTS
    sta railset
    lda #MOLDING_PLAIN*DISTS
    adc wdist
    sta moldset
    FIND_HEART
@lines:
    lda #STEPS_BANK
    sta $5114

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
    lda baseset
    sta eset
    lda wpal
    sta epa
    lda spal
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
    cmp #ROW0
    beq :+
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
    lda moldset
    sta eset
    lda spal
    sta epa
    lda wpal
    sta epb
    jsr edge_rows
@noceil:
    lda toprow
    cmp botend
    bcc :+
    rts

:   ldx cur
    lda eye
    clc
    sbc fh,x
    bcc @above
    sbc #RAIL - 1
    beq @above
    bcc @above
    tay
    lda logt,y
    clc
    adc s
    LOOKUP expf
    jmp @found
@above:
    lda fh,x
    clc
    adc #RAIL
    jsr project
@found:
    cmp #160
    bcc :+
    jmp wall_top                ; below the screen
:   sta ey
    ldx #2
    lda wrise+2
    bpl :+
    jsr new_line
:   lda wrise+2
    sta erise
    lda railset
    sta eset
    lda ey
    clc
    adc wfirst+2
    tay
    lda rowof,y
    sta elo
    lda ey
    clc
    adc wlast+2
    tay
    ldx rowof,y
    inx
    jmp wall_bands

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
    .byte BASE_PLAIN*DISTS, MOLDING_PLAIN*DISTS, RAIL_BOARDS*DISTS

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
    lda (p_m),y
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
    ldy col
    lda s
    sta zbuf,y
    sta done,y
    sta exact,y
    jsr shared_wall
    dec left
    dec col
    rts

; The open rows show the wall: two bands with a rail between them, maybe hearts at the top. Leaves
; carry set.
wall:
    lda s
    lsr
    lsr
    lsr
    lsr
    ldy kface
    ora leanof,y
    tay
    lda gradeof,y
    ora wpal
    sta exup
    sta exlow
    ldy s
    lda levelof,y
    sta tile
    sta tilelow
    ldx style
    bne @stripes
    eor wstate                  ; both have the plain tile's bit
    sta tile
    sta tilelow
    lda exup
    sec
    sbc #W_STRIPES - W_BOARDS
    sta exlow
    adc #W_SEAMS - W_BOARDS - 1
    sta exup
    jmp @rail
@stripes:
    lda wstate
    and #15
    eor tile
    sta tile
    lda wstate
    cmp #16
    bcc @rail
    lda exup
    adc #W_NARROW - W_STRIPES - 1
    sta exup
@rail:
    ldx cur
    lda eye
    clc
    sbc fh,x
    bcc @above
    sbc #RAIL - 1
    beq @above
    bcc @above
    tay
    lda logt,y
    clc
    adc s
    LOOKUP expf
    jmp @found
@above:
    lda fh,x
    clc
    adc #RAIL
    jsr project
@found:
    cmp #160
    bcc :+
    jmp wall_top                ; below the screen
:   sta ny
    sta ey
    RISE_AT
    ldx railset
    stx eset
    FIRST_ROW
    sta elo
    ldy erise
    clc
    LAST_ROW
    tax
    inx
; Its bands and rail. X = the row after the rail, elo = its first one.
wall_bands:
    cpx toprow
    bcs :+
    ldx toprow
:   lda botend
    sta rend
    cpx botend
    bcs @tight
    stx lim
    lda exlow
    sta exv
    lda tilelow
    jsr const_rows
    jmp @line
@tight:
    sta lim
@line:
    ldx elo
    cpx toprow
    bcs :+
    ldx toprow
:   cpx lim
    bcs :+
    lda wpal
    sta epa
    sta epb
    jsr edge_rows
:   lda elo
    cmp botend
    bcc :+
wall_top:
    lda botend
:   sta rend
    lda exup
    sta exv
    ldx toprow
    stx rfrom
    lda tile
    jsr const_rows
    lda style
    bne @done
    lda hsize
    bmi @done
    ldy hdx
    iny
    beq @done
    lda wpal
    sta spal
    ldx cur
    lda ch,x
    sec
    sbc #BORDER
    jsr border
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

; A line at `ny`. A = its kind * DISTS or a set for distance 0; the distance is added here. Gives its
; set, its rise across the column, and its first and last row.
line:
    clc
    adc edist
    tax
    stx eset
    RISE_AT
    LAST_ROW
    sta ehi
    ldy erise
    FIRST_ROW
    sta elo
    rts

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

; Floor of sector X from the open bottom up to a new line at `ny`. lh = its log height, A = the
; line's kind.
fill_floor:
    pha
    lda fpal,x
    sta spal
    jsr resolve_bot
    pla
    jsr line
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
    lda eset
    sta bset
    lda erise
    sta brise
    lda elo
    sta blo
    lda spal
    sta bpal
    lda ny
    sta boty
    lda #1
    sta bopen
    rts

fill_ceil:
    pha
    lda cpal,x
    sta spal
    jsr resolve_top
    pla
    jsr line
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
    lda eset
    sta tset
    lda erise
    sta trise
    lda ehi
    sta thi
    lda spal
    sta tpal
    lda ny
    sta topy
    lda #1
    sta topen
    rts

; The waiting lines meet what is drawn next, whose palette is spal.
resolve_bot:
    lda bopen
    beq @none
    lda #0
    sta bopen
    ldx blo
    cpx toprow
    bcs :+
    ldx toprow
:   lda botend
    sta lim
    cpx botend
    bcs @none
    stx botend
    lda bset
    sta eset
    lda brise
    sta erise
    lda boty
    sta ey
    lda spal
    sta epa
    lda bpal
    sta epb
    jmp edge_rows
@none:
    rts

resolve_top:
    lda topen
    beq @none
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
    bcs @none
    sta toprow
    lda tset
    sta eset
    lda trise
    sta erise
    lda topy
    sta ey
    lda tpal
    sta epa
    lda spal
    sta epb
    jmp edge_rows
@none:
    rts

; Rows X..lim-1 of the line `eset` at screen y `ey`. epa and epb: palettes above and below it.
edge_rows:
    ldy ey
    lda splitof,y
    sta split
    ldy eset
    cpx #ROWMID
    bcs @low
    lda lim
    cmp #ROWMID+1
    bcc @high
    pha                         ; each half of the screen has its own tiles
    lda #ROWMID
    sta lim
    clc
    jsr @high
    pla
    sta lim
    ldx #ROWMID
    ldy eset
    sec
@low:
    lda lowbank,y
    sta $5115
    lda lowchr,y
    sta echr
    lda lowpage,y               ; one less than the page, for the carry
    bne @draw
@high:
    lda highbank,y
    sta $5115
    lda highchr,y
    sta echr
    lda highpage,y
@draw:
    ldy erise
    adc risepage,y
    sta ep+1
    lda ey
    adc riseat,y                ; carry is clear
    clc
    adc rowneg-ROW0,x
    tay
@row:
    stx rp+1
    lda (ep),y
    sty idx
    ldy col
    sta (rp),y
    ldy colx
    lda epb
    cpx split
    bcs :+
    lda epa
:   ora echr
    sta (rp),y
    inx
    cpx lim
    bcs @done
    lda idx
    sbc #7                      ; carry is clear
    tay
    bcs @row
@done:
    rts

; ---------------------------------------------------------------- walls

; State and hearts of a door
find_heart:
    FIND_U
    FIND_SIDE
    WALL_TABLES
    lda boardsbank,y
    sta $5114
    lda uu
    and #63
    tay
    lda (jv),y
    sta wstate
    FIND_HEART
    lda #STEPS_BANK
    sta $5114
    rts

; The plain face of a step or lintel: A = tile, exv = its bank and palette
step_tile:
    lda s
    lsr
    lsr
    lsr
    lsr
    ldy kface
    ora leanof,y
    tay
    lda gradeof,y
    ora spal
    sta exv
    ldy s
    lda levelof,y
    rts

; A heart whose middle is A high, over rows rfrom..rend-1, if there is one in this column
border:
    jsr project
    sta hy
    ; how far this heart is from the line at the column's middle
    lsr
    lsr
    tay
    lda (kp),y
    tay
    lda shiftpage,y
    sta jv+1
    lda shiftlo,y
    sta jv
    lda #LOGS_BANK
    sta $5114
    ldy hdx
    lda (jv),y
    clc
    adc hy
    ldy #STEPS_BANK
    sty $5114
    cmp #8
    bcc :+
    cmp #77                     ; lower ones would be cut in half
    bcc :++
:   rts
:   sta hy
    ldx col
    sta marks,x
    lda hsize
    asl
    ldy la
    cpy #SQUEEZED
    bcs :+
    ora #1
:   tax
    lda heartbank,x
    sta $5115
    lda heartchr,x
    ora spal
    sta echr
    ldy hdx
    lda heartpage,x
    clc
    adc dxpage,y
    sta ep+1
    lda dxat,y
    sta t0
    ldy hsize
    lda hy
    adc heartlast,y
    tax
    lda rowof,x
    adc #1
    cmp rend
    bcc :+
    lda rend
:   cmp #ROWMID                 ; only the tiles above the horizon include hearts
    bcc :+
    lda #ROWMID
:   sta lim
    lda hy
    clc
    adc heartfirst,y
    tax
    lda rowof,x
    cmp rfrom
    bcs :+
    lda rfrom
:   tax
    cpx lim
    bcs @out
    lda t0
    adc hy                      ; carry is clear
    clc
    adc rowneg-ROW0,x
    tay
@row:
    lda (ep),y
    beq @next                   ; nothing of the heart here
    stx rp+1
    sty idx
    ldy col
    sta (rp),y
    ldy colx
    lda echr
    sta (rp),y
    ldy idx
@next:
    inx
    cpx lim
    bcs @out
    tya
    sbc #7                      ; carry is clear
    tay
    bcs @row
@out:
    rts

.segment "DRAW"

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
