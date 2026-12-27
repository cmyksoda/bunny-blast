; The renderer: one ray per 8-pixel column, front to back, straight into tile numbers.
;
; Rows are kept as pages of the compose buffer (ROW0 = top of the view), so a row number
; can be stored straight into a pointer's high byte.

STEPS_BANK = $80 | B_STEPS      ; what $8000 shows unless something else is being looked up
LOGS_BANK  = $80 | B_LOGS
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
    ; Even columns first. If a busy view runs late, the odd ones copy them instead.
    lda #COL_LAST-1
    sta col
@even:
    jsr column
    dec col
    dec col
    lda col
    cmp #COL_FIRST
    bcs @even
    ldx #0
    lda #$FF
    sta quota
odd_column:
    stx odd
    lda odds,x
    sta col
    ; Time left? The last picture still waiting its turn means plenty.
    lda ready
    ora frozen
    bne @full
    lda ticks
    cmp #TICK_LAST
    bcs late_column
    cmp #TICK_LAST-1
    bne @full
    lda quota                   ; about two thirds of a video frame to go
    bpl :+
    lda #CROWD-1                ; sprites come last, and a crowd of them needs the time more
    cmp nfound
    lda #ODD_QUOTA
    sbc #0
    cpx #SLOW                   ; few odd columns by now: this view's columns take long
    sbc #0
    sta quota
:   beq late_column
    dec quota
@full:
    jsr column
next_odd:
    ldx odd
    inx
    cpx #COLUMNS_ODD
    bne odd_column
    rts
late_column:
    ldx col
    lda zbuf-1,x
    sta zbuf,x
    jsr copy_column
    jmp next_odd

; From the middle outward, so copies land at the edges of the view.
odds:
    .byte 15, 17, 13, 19, 11, 21, 9, 23, 7, 25, 5, 27, 3, 29
COLUMNS_ODD = * - odds
.assert COLUMNS_ODD * 2 = COL_LAST - COL_FIRST + 1, error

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
    lda #STEPS_BANK
    sta $5114
    ldx octn
    lda lies,x
    sta lie+1
    clc
    adc #8
    sta sides+1
    lda octants,x
    sta jv
    lda octants+1,x
    sta jv+1
    lda home
    sta cur
    lda #160
    sta boty
    lda #ROWEND
    sta botend
    lda #ROW0
    sta toprow
    lda #0
    sta topy
    sta bopen
    sta topen
    jmp (jv)

lies:                           ; the slanted lines' tables, by octant * 2
    .repeat 8, i
    .byte >cut_at + i, 0
    .endrepeat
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
    lda new
    sta cur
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
    jsr const_rows
    ldy new
    lda rpat,y
    bne @leave
    ldx cur
    lda ch,x
    sec
    sbc ch,y
    cmp #TALL
    bcc @leave
    jsr find_u
    jsr face_across
    jsr find_heart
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
@leave:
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

; Y = the rise of a line at `ny`. Keeps X.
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
:   sty erise
.endmacro

; The rest of the column is the wall `new`: floor and ceiling up to it, then the wall itself. All
; its lines are drawn at once, since both sides are known.
last_wall:
    ldy col
    lda s
    sta zbuf,y
    ldx new
    lda rpal,x
    sta wpal
    lda umode
    beq :+
    jsr find_u
:   lda s
    clc
    adc la
    bcs :+
    lda #0
:   sta across
    jsr wall_sets

    ldx cur
    ldy lf,x
    beq @nofloor
    sty lh
    tya
    clc
    adc s
    LOOKUP expf
    cmp boty
    bcc @floor
@nofloor:
    lda wpal
    sta spal
    jsr resolve_bot
    jmp @ceil
@floor:
    sta ny
    sta ey
    lda fpal,x
    sta spal
    lda bopen
    beq :+
    jsr resolve_bot
    lda ny
    sta ey
:   ldy base
    lda setof,y
    clc
    adc edist
    sta eset
    tax
    RISE_AT
    lda ny                      ; its trim is all above the line
    clc
    adc lastadd,y
    sta t0
    lda ny
    clc
    adc firstadd,y
    sec
    sbc reachup,x
    tay
    lda rowof,y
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
:   lda botend
    sta lim
    ldx elo
    cpx toprow
    bcs :+
    ldx toprow
:   cpx lim
    bcs @ceil
    stx botend
    lda wpal
    sta epa
    lda spal
    sta epb
    jsr edge_rows

@ceil:
    ldx cur
    ldy lc,x
    beq @noceil
    sty lh
    tya
    clc
    adc s
    LOOKUP expc
    cmp topy
    beq @noceil
    bcs @ceiling
@noceil:
    lda wpal
    sta spal
    jsr resolve_top
    jmp @wall
@ceiling:
    sta ny
    lda cpal,x
    sta spal
    lda topen
    beq :+
    jsr resolve_top
:   ldy molding
    lda setof,y
    clc
    adc edist
    sta eset
    tax
    RISE_AT
    lda ny                      ; all of this trim is below the line
    clc
    adc lastadd,y
    clc
    adc reachdown,x
    sta t0
    lda ny
    clc
    adc firstadd,y
    tay
    lda rowof,y
    cmp botend
    bcc :+
    lda botend
:   sta rend
    ldy t0
    ldx rowof,y
    inx
    stx elo                     ; end of the trim's rows
    cmp toprow
    beq :+
    bcc :+
    jsr ceil_rows
    lda rend
    sta toprow
:   lda elo
    cmp botend
    bcc :+
    lda botend
:   sta lim
    ldx toprow
    cpx lim
    bcs @wall
    sta toprow
    lda ny
    sta ey
    lda spal
    sta epa
    lda wpal
    sta epb
    jsr edge_rows
@wall:
    lda toprow
    cmp botend
    bcs @out
    jmp wall
@out:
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

.segment "DRAW"

; ---------------------------------------------------------------- lines across a column

; A line at `ny`. A = its kind * DISTS or a set for distance 0; the distance is added here. Gives its
; set, its rise across the column, and its first and last row.
line:
    clc
    adc edist
    tax
    stx eset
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
:   sty erise
    lda ny
    clc
    adc firstadd,y
    sec
    sbc reachup,x
    sta t0
    lda ny
    clc
    adc lastadd,y
    clc
    adc reachdown,x
    tay
    lda rowof,y
    sta ehi
    ldy t0
    lda rowof,y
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
    cpx #ROWMID
    bcs @low
    lda lim
    cmp #ROWMID+1
    bcc @high
    pha                         ; each half of the screen has its own tiles
    lda #ROWMID
    sta lim
    jsr @high
    pla
    sta lim
    ldx #ROWMID
@low:
    ldy eset
    lda lowbank,y
    sta $5115
    lda lowchr,y
    sta echr
    lda lowpage,y
    jmp @draw
@high:
    ldy eset
    lda highbank,y
    sta $5115
    lda highchr,y
    sta echr
    lda highpage,y
@draw:
    ldy erise
    clc
    adc risepage,y
    sta ep+1
    lda ey
    adc riseat,y                ; carry is clear
    clc
    adc rowneg-ROW0,x
    tay
    lda ey                      ; first row whose palette is the lower one
    clc
    adc #4
    lsr
    lsr
    lsr
    ora #ROW0
    sta split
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

.segment "CODE"

; ---------------------------------------------------------------- walls

; Where along the face the ray hit it: acc / m for the faces across the ray's lesser axis
find_u:
    lda umode
    beq @out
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
    lda #0
    sta umode
@out:
    rts

; Scale of the face across the screen
face_across:
    lda s
    clc
    adc la
    bcs :+
    lda #0
:   sta across
    rts

; Bank of a pair for `across`, then its tables' addresses
.macro WALL_BANK pair
    lda across
    asl
    lda #($80 | pair) >> 1
    rol
    sta $5114
.endmacro
.assert (B_BOARDS | B_STRIPES) & 1 = 0, error

; jv = 128-entry page for `across`, from `base_` on
.macro HALF_PAGE base_
    lda across
    and #$78
    lsr
    lsr
    lsr
    ora #>(base_)
    sta jv+1
    lda across
    and #4
    asl
    asl
    asl
    asl
    asl
    sta jv
.endmacro

; The states of this column of the wall `new`, and the kinds of its lines
wall_sets:
    ldx new
    lda rpat,x
    sta style
    bne @stripes
    WALL_BANK B_BOARDS
    lda across
    and #$70
    lsr
    lsr
    lsr
    lsr
    ora #$80
    sta jv+1
    lda across
    and #$0C
    asl
    asl
    asl
    asl
    sta jv
    lda uu
    and #63
    tay
    lda (jv),y
    tay
    and #15
    sta wstate
    tya
    lsr
    lsr
    lsr
    lsr
    tay
    clc
    adc #BASE_BOARDS
    sta base
    tya
    adc #RAIL_BOARDS
    sta rail
    lda #MOLDING_PLAIN
    sta molding
    jsr heart_here
    lda #STEPS_BANK
    sta $5114
    rts
@stripes:
    WALL_BANK B_STRIPES
    HALF_PAGE $8000
    lda uu
    and #127
    tay
    lda (jv),y
    sta wstate
    lda jv+1
    ora #$10
    sta jv+1
    lda (jv),y
    tay
    clc
    adc #MOLDING_STRIPES
    sta molding
    tya
    adc #RAIL_STRIPES
    sta rail
    lda #BASE_PLAIN
    sta base
    lda #STEPS_BANK
    sta $5114
    rts

; Size of the hearts here and where the nearest one is. hsize negative: too far away for any
find_heart:
    WALL_BANK B_BOARDS
    jsr heart_here
    lda #STEPS_BANK
    sta $5114
    rts
heart_here:
    ldy s
    lda heartof,y
    sta hsize
    bmi @out
    HALF_PAGE $9000
    lda uu
    and #127
    tay
    lda (jv),y
    sta hdx
@out:
    rts

; The haze on this face: `level` for the tile, `grade` for the bank of the plain and striped ones
haze:
    lda s
    lsr
    lsr
    lsr
    lsr
    ldy kface
    ora leanof,y
    tay
    lda gradeof,y
    sta grade
    ldy s
    lda levelof,y
    sta level
    rts

; The plain face of a step or lintel: A = tile, exv = its bank and palette
step_tile:
    jsr haze
    lda grade
    ora spal
    sta exv
    lda level
    ora #8
    rts

; The open rows show a wall: two bands with a rail between them, maybe hearts at the top. Leaves
; carry set.
wall:
    jsr haze
    lda grade
    ora wpal
    sta exv
    sta exlow
    lda level
    ora #8
    sta tile
    sta tilelow
    lda style
    bne @stripes
    lda exv
    sec
    sbc #W_STRIPES - W_BOARDS
    sta exlow
    lda level
    ora wstate
    sta tilelow
    jmp @rail
@stripes:
    lda wstate
    and #15
    ora level
    sta tile
    lda wstate
    cmp #16
    bcc @rail
    lda exv
    adc #W_NARROW - W_STRIPES - 1
    sta exv
@rail:
    ldx cur
    lda fh,x
    clc
    adc #RAIL
    jsr project
    cmp #160
    bcc :+
    jmp @upper                  ; below the screen
:   sta ny
    sta ey
    ldy rail
    lda setof,y
    clc
    adc edist
    sta eset
    tax
    RISE_AT
    lda ny
    clc
    adc lastadd,y
    clc
    adc reachdown,x
    sta t0
    lda ny
    clc
    adc firstadd,y
    sec
    sbc reachup,x
    tay
    lda rowof,y
    sta elo
    ldy t0
    ldx rowof,y
    inx
    ; the band below
    cpx toprow
    bcs :+
    ldx toprow
:   cpx botend
    bcs @tight
    stx lim
    lda botend
    sta rend
    ldy exv
    sty savex
    lda exlow
    sta exv
    lda tilelow
    jsr const_rows
    lda savex
    sta exv
    jmp @line
@tight:
    lda botend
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
@upper:
    lda botend
:   sta rend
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

.segment "DRAW"

; A heart whose middle is A high, over rows rfrom..rend-1, if there is one in this column
border:
    jsr project
    sta hy
    ; how far this heart is from the line at the column's middle
    lsr
    lsr
    tay
    lda (kp),y
    pha
    lsr
    lsr
    clc
    adc #$80 + SHIFT_PAGE
    sta jv+1
    lda #LOGS_BANK
    sta $5114
    pla
    lsr
    ror
    ror
    and #$C0
    sta jv
    ldy hdx
    lda (jv),y
    clc
    adc hy
    ldy #STEPS_BANK
    sty $5114
    sec                         ; from 8 to 150
    sbc #8
    cmp #143
    bcc :+
    rts
:   adc #8
    sta hy
    lda hsize
    asl
    ldy la
    cpy #SQUEEZED
    bcs :+
    ora #1
:   tax
    lda hdx
    lsr
    lsr
    clc
    adc heartpage,x
    tay
    lsr
    lsr
    lsr
    lsr
    lsr
    clc
    adc #$80 | B_HEARTS
    sta $5115
    tya
    and #31
    ora #$A0
    sta ep+1
    lda heartchr,x
    ora spal
    sta echr
    ldy hsize
    lda hy
    clc
    adc heartrows,y
    lsr
    lsr
    lsr
    ora #ROW0
    clc
    adc #1
    cmp rend
    bcc :+
    lda rend
:   sta lim
    lda hy
    sec
    sbc heartrows,y
    bcs :+
    lda #0
:   lsr
    lsr
    lsr
    ora #ROW0
    cmp rfrom
    bcs :+
    lda rfrom
:   tax
    cpx lim
    bcs @over
    lda hdx
    lsr
    ror
    ror
    and #$C0
    sta t0
    txa
    asl
    asl
    asl
    eor #$FF
    sec
    adc hy
    clc
    adc #14
    ora t0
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
    bcs @over
    tya
    sbc #7                      ; carry is clear
    tay
    bcs @row
@over:
    rts

; One tile (A) from row X to rend-1.
const_rows:
    sta wtile
    cpx rend
    bcs @done
    cpx #ROWMID
    bcs @lower
    lda rend
    cmp #ROWMID
    bcc :+
    lda #ROWMID
:   clc
    adc upper-ROW0,x
    tay
    lda constt_lo,y
    sta jv
    lda constt_hi,y
    sta jv+1
    ldx col
    lda wtile
    jsr go
    ldx #ROWMID
    cpx rend
    bcs @done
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

go: jmp (jv)
.segment "CODE"
