; The renderer: one ray per 8-pixel column, front to back, straight into tile numbers.
;
; Rows are kept as pages of the compose buffer (ROW0 = top of the view), so a row number
; can be stored straight into a pointer's high byte.

KAPPA_BANK = $80 | B_KAPPA
LOGS_BANK  = $80 | B_LOGS
SOLID      = 48                 ; first solid sector id
CUT        = 64                 ; first number of a cell with a slanted line through it
CUTS_BANK  = $80 | 91
ROWMID     = ROW0 + 10          ; first row below the horizon
ROWEND     = ROW0 + 20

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

    lda eye
    asl
    asl
    asl
    sta eyev
    lda #0
    sta fbase
    sta cbase

    lda theta
    lsr
    lsr
    lsr
    lsr
    lsr
    ora #$80 | B_THETA
    sta thbank
    lda #$FF
    sta sidec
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
    CODEBANK 83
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
    tax
    lda thcls,x
    sta combo0
    lda fxp
    asl
    sta t0                      ; x and y inside the half-cell pattern
    lda fyp
    asl
    sta t1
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
    lda t1                      ; u = -y, v = x
    eor #$FF
    ldx t0
    jmp @set
@q0:
    lda t0
    ldx t1
    jmp @set
@q1:
    lda t0                      ; u = y, v = -x
    eor #$FF
    tax
    lda t1
    jmp @set
@q2:
    lda t1
    eor #$FF
    tax
    lda t0
    eor #$FF
@set:
    lsr
    lsr
    lsr
    lsr
    ora #$80
    .repeat PATTERN_ROWS, i
    sta ur + i*2 + 1
    .endrepeat
    txa
    lsr
    lsr
    lsr
    lsr
    ora #$90
    .repeat PATTERN_ROWS, i
    sta vr + i*2 + 1
    .endrepeat
    rts

; ---------------------------------------------------------------- one column

column:
    lda thbank
    sta $5114
    ldy col
    tya
    ora #32
    sta colx
    lda side,y
    cmp sidec
    beq @side
    sta sidec
    clc
    adc combo0
    sta chrc
    adc #$80 | B_CEIL
    sta tbank
    adc #B_FLOOR - B_CEIL
    sta fbank
@side:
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
    tax
    lda #($80 | B_UV) >> 1
    rol
    sta uvbank
    lda #KAPPA_BANK
    sta $5114
    stx octn
    lda lies,x
    sta lie+1
    adc #8                      ; carry is clear after the rol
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
    lda #0
    sta topy
    lda #ROW0
    sta toprow
    lda #$FF
    sta bpf
    sta tpf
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
    sta kp0+1
    sta kp1+1
    sta kp2+1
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
    sta kp0+1
    sta kp1+1
    sta kp2+1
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
    bcs event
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
    jmp event
@missed:
    clc
    rts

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

; A = scale + log height already added: screen y from one of the 512-entry tables.
.macro LOOKUP table
    tay
    bcs :+
    lda table,y
    bcc :++
:   lda table+256,y
:
.endmacro

; The ray moves from sector `cur` into the cell or sector `new` at scale `s`. Carry set: column
; finished.
event:
    ldx cur
    ldy new
    cpy #CUT
    bcs cut_cell
    lda s
    cmp #S_FAR
    bcs @near
    jmp last_haze
@near:
    cpy #SOLID
    bcc @open
    jmp last_wall
@open:
    lda fid,x
    cmp fid,y
    beq @floor_done

    lda lf,x
    beq @hidden
    sta lh
    clc
    adc s
    LOOKUP expf
    sta ny
    clc
    adc #THIN
    cmp boty
    bcs @hidden
    jsr fill_floor
    lda ny
    sta boty
    jsr riser_top
    bcs @floor_only
    jsr edge_floor_wall
    jmp @riser
@floor_only:
    lda #0
    jsr leave_bot
    jmp @floor_done
@hidden:
    jsr riser_top
    bcs @floor_done
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_bot_wall
@riser:
    lda stepy
    sta ny
    jsr fill_riser
    lda #8
    jsr leave_bot
@floor_done:

    ldy new
    ldx cur
    lda cid,x
    cmp cid,y
    beq @ceil_done
    lda lc,x
    beq @hiddenc
    sta lh
    clc
    adc s
    LOOKUP expc
    sta ny
    cmp #THIN+1
    bcc @hiddenc
    sbc #THIN
    cmp topy
    beq @hiddenc
    bcc @hiddenc
    jsr fill_ceil
    lda ny
    sta topy
    jsr lintel_bottom
    bcs @ceil_only
    jsr edge_ceil_wall
    jmp @lintel
@ceil_only:
    lda #0
    jsr leave_top
    jmp @ceil_done
@hiddenc:
    jsr lintel_bottom
    bcs @ceil_done
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_top_wall
@lintel:
    lda stepy
    sta ny
    jsr fill_lintel
    lda #16
    jsr leave_top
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
    lda tpal
    sta spal
    lda tpf
    and #16
    beq :+
    jsr resolve_bot_wall
    jmp :++
:   jsr resolve_bot_flat
:   lda bpal
    sta spal
    jsr resolve_top_flat
    sec
    rts

; Is there a step up into `new` that shows? Carry clear: yes, its top edge is at `stepy`.
riser_top:
    ldx cur
    ldy new
    lda fh,x
    cmp fh,y
    bcs @out
    lda lf,y
    beq @above
    clc
    adc s
    LOOKUP expf
    jmp @have
@above:                         ; higher than the eye
    lda fh,y
    jsr project
@have:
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
    lda lc,y
    beq @below
    clc
    adc s
    LOOKUP expc
    jmp @have
@below:                         ; lower than the eye
    lda ch,y
    jsr project
    cmp #160
    bcc @have
    lda #159
@have:
    sta stepy
    lda topy
    clc
    adc #THIN
    cmp stepy
@out:
    rts

last_haze:
    ldy col
    lda #0
    sta zbuf,y
    jsr floor_to_here
    lda #0
    sta spal
    jsr resolve_bot_flat
    jsr ceil_to_here
    lda #0
    sta spal
    sta exv
    jsr resolve_top_flat
    ldx toprow
    cpx botend
    bcs @closed
    lda #0
    jsr const_rows
@closed:
    sec
    rts

last_wall:
    ldy col
    lda s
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
    jsr fill_floor
    jsr edge_floor_wall
    jmp @ceil
@nofloor:
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_bot_wall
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
    bcc @noceil
    sta ny
    jsr fill_ceil
    jsr edge_ceil_wall
    jmp @wall
@noceil:
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_top_wall
@wall:
    ldx toprow
    cpx botend
    bcs @closed
    jsr wall_rows
@closed:
    sec
    rts

; X = cur. Runs its floor out to the haze, leaving an edge that melts into it.
floor_to_here:
    lda lf,x
    beq @out
    sta lh
    clc
    adc s
    LOOKUP expf
    cmp boty
    bcs @out
    sta ny
    jsr fill_floor
    lda #0
    jmp leave_bot
@out:
    rts

ceil_to_here:
    ldx cur
    lda lc,x
    beq @out
    sta lh
    clc
    adc s
    LOOKUP expc
    cmp topy
    beq @out
    bcc @out
    sta ny
    jsr fill_ceil
    lda #0
    jmp leave_top
@out:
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

; ---------------------------------------------------------------- fills

; Offsets into the floor pattern tables for this column. Y = log height.
.macro FLAT_SCALE
    lda flog,y
    clc
    adc lu
    bcs :+
    lda #0
:   sta ku
    lda flog,y
    clc
    adc lv
    bcs :+
    lda #0
:   sta kv
.endmacro

; Point the row tables at height class A (a page of $A000), then set the attribute.
.macro FLAT_PAGES ptrs, cache
    cmp cache
    beq :+
    sta cache
    clc
    .repeat PATTERN_ROWS, i
    sta ptrs + i*2 + 1
    .if i < PATTERN_ROWS-1
    adc #1
    .endif
    .endrepeat
:   lda chrc
    ora fmat
    sta exv
.endmacro

; Maps the tile numbers of this column and pattern: the second pattern's banks sit PATTERN_STEP higher.
.assert PATTERN_STEP = 16 << 2 && ((B_FLOOR + 14) | (B_CEIL + 14)) & PATTERN_STEP = 0, error
.macro PATTERN_BANK bank
    lda fmat
    and #16
    asl
    asl
    ora bank
    sta $5115
.endmacro

; Floor of sector X from the open bottom up to screen y `ny`. lh = its log height.
fill_floor:
    lda fpal,x
    sta fmat
    and #$C0
    sta spal
    bit bpf
    bmi :+
    jsr resolve_bot_flat
:   lda ny
    lsr
    tay
    lda (kp1),y                 ; rows below the new edge, down to the last one open
    cmp toprow
    bcs :+
    lda toprow
:   cmp botend
    bcs @none
    tax
    lda lower-ROW0,x
    adc botend                  ; carry is clear
    stx botend
    tax
    CODEBANK 84
    lda floor_lo,x
    sta jv
    lda floor_hi,x
    sta jv+1
    ldy lh
    FLAT_SCALE
    lda fpage,y
    FLAT_PAGES fpf, fbase
    PATTERN_BANK fbank
    lda uvbank
    sta $5114
    ldx col
    jsr go
    lda #KAPPA_BANK
    sta $5114
@none:
    rts

; The step up into `new`, whose top edge is at `ny`. Whatever is below it is drawn already.
fill_riser:
    lda ny
    lsr
    tay
    lda (kp1),y
    cmp toprow
    bcs :+
    lda toprow
:   cmp botend
    bcs @none
    pha
    tax
    jsr step_rows
    pla
    sta botend
@none:
    rts

; The new edge at `ny` waits for whatever turns out to be above it. A = kind bit.
leave_bot:
    ldx s
    ora fogl,x
    sta bpf
    lda ny
    sta boty
    lsr
    tay
    lda (kp0),y
    sta blo
    lda (kp2),y
    sta bstep
    lda spal
    sta bpal
    rts

fill_ceil:
    lda cpal,x
    sta fmat
    and #$C0
    sta spal
    bit tpf
    bmi :+
    jsr resolve_top_flat
:   lda ny
    lsr
    tay
    lda (kp0),y                 ; rows above the new edge
    cmp botend
    bcc :+
    lda botend
:   cmp toprow
    beq @none
    bcc @none
    tax
    lda above-ROW0,x
    sbc toprow                  ; carry is set
    stx toprow
    tax
    CODEBANK 85
    lda ceil_lo,x
    sta jv
    lda ceil_hi,x
    sta jv+1
    ldy lh
    FLAT_SCALE
    lda cpage,y
    FLAT_PAGES fpc, cbase
    PATTERN_BANK tbank
    lda uvbank
    sta $5114
    ldx col
    jsr go
    lda #KAPPA_BANK
    sta $5114
@none:
    rts

fill_lintel:
    lda ny
    lsr
    tay
    lda (kp0),y
    cmp botend
    bcc :+
    lda botend
:   cmp toprow
    beq @none
    bcc @none
    ldx botend
    stx savend
    sta botend
    ldx toprow
    jsr step_rows
    lda botend
    sta toprow
    lda savend
    sta botend
@none:
    rts

leave_top:
    ldx s
    ora fogl,x
    sta tpf
    lda ny
    sta topy
    lsr
    tay
    lda (kp1),y
    sta thi
    lda (kp2),y
    sta tstep
    lda spal
    sta tpal
    rts

go: jmp (jv)

; ---------------------------------------------------------------- edges

; Draws rows X..lim-1 of a boundary at screen y `yy`. Y = edge set; `step` packs its slope;
; pal_above and pal_below are the palettes on each side.
.macro EDGE_ROWS step, yy, pal_above, pal_below
    .local row, lower, put, done
    lda pf_bank,y
    sta $5115
    lda step
    and #7
    clc
    adc pf_page,y
    sta ep+1
    lda pf_chr,y
    sta echr
    lda step
    and #$C0
    clc
    adc yy
    clc
    adc rowoff-ROW0,x
    tay
row:
    stx rp+1
    sty idx
    lda (ep),y
    ldy col
    sta (rp),y
    lda idx
    and #32
    beq lower
    lda pal_above
    jmp put
lower:
    lda pal_below
put:
    ora echr
    ldy colx
    sta (rp),y
    inx
    cpx lim
    bcs done
    lda idx
    sbc #7                      ; carry is clear
    tay
    jmp row
done:
.endmacro

; The waiting bottom edge meets the surface now being drawn above it.
.macro RESOLVE_BOT kind
    .local none
    ldy bpf
    bmi none
    ldx blo
    cpx toprow
    bcs :+
    ldx toprow
:   cpx botend
    bcs none
    lda botend
    sta lim
    stx botend
    .if kind
    tya
    ora #16
    tay
    .endif
    EDGE_ROWS bstep, boty, spal, bpal
none:
    rts
.endmacro

.macro RESOLVE_TOP kind
    .local none
    ldy tpf
    bmi none
    lda thi
    cmp botend
    bcc :+
    lda botend
:   ldx toprow
    cmp toprow
    beq none
    bcc none
    sta lim
    sta toprow
    .if kind
    tya
    ora #8
    tay
    .endif
    EDGE_ROWS tstep, topy, tpal, spal
none:
    rts
.endmacro

resolve_bot_flat: RESOLVE_BOT 0
resolve_bot_wall: RESOLVE_BOT 1
resolve_top_flat: RESOLVE_TOP 0
resolve_top_wall: RESOLVE_TOP 1

; The flat just drawn (palette spal) meets the wall of `new` at `ny`: both sides are known,
; so the edge is drawn at once. Leaves spal = the wall's palette.
.macro EDGE_NOW top
    .local none
    lda spal
    sta fpalc
    ldx new
    lda rpal,x
    sta spal
    lda ny
    lsr
    tay
    lda (kp2),y
    sta estep
    .if top
    lda (kp1),y
    cmp botend
    bcc :+
    lda botend
:   ldx toprow
    cmp toprow
    beq none
    bcc none
    sta lim
    sta toprow
    ldy s
    lda fogl,y
    ora #8
    .else
    lda (kp0),y
    cmp toprow
    bcs :+
    lda toprow
:   cmp botend
    bcs none
    tax
    lda botend
    sta lim
    stx botend
    ldy s
    lda fogl,y
    ora #16
    .endif
    tay
    .if top
    EDGE_ROWS estep, ny, fpalc, spal
    .else
    EDGE_ROWS estep, ny, spal, fpalc
    .endif
none:
    lda #$FF
    .if top
    sta tpf
    .else
    sta bpf
    .endif
    rts
.endmacro

edge_floor_wall: EDGE_NOW 0
edge_ceil_wall:  EDGE_NOW 1

; ---------------------------------------------------------------- walls

; Like wall_rows, but hazy steps and lintels get one plain tile.
step_rows:
    ldy s
    lda fogl,y
    cmp #PLAIN_FOG
    bcc wall_rows
    tay
    lda spal
    ora #C_MISC
    sta exv
    tya
    jmp const_rows

; The face of `new` at this crossing, from row X to botend-1. spal = its palette.
wall_rows:
    stx ra
    ldy umode
    beq @haveu
    ; minor face: how far along did the ray cross? acc / m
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
@haveu:
    ldx kp0+1
    lda kvb-$80,x
    sta $5114
    ldy la
    lda $8000+W_RATIO,y
    ldy new
    clc
    adc rpat,y
    ldx s
    adc sc16,x
    tay                         ; wall index
    lda $8000+W_CHR,y
    ora spal
    sta exv
    cpy #48
    bcs @textured

    tya                         ; stripes don't change down a column: one tile does it
    asl
    asl
    asl
    sta sp_
    lda #>($8000+W_STRIPE)
    adc #0
    sta sp_+1
    lda uu
    lsr
    lsr
    lsr
    and #7
    tay
    lda (sp_),y
    ldx ra
    jsr const_rows
    lda #KAPPA_BANK
    sta $5114
    rts

@textured:
    lda uu
    and #63
    lsr
    lsr
    cpx #112                    ; far walls keep fewer texture positions
    bcs @fine
    lsr
    cpx #64
    bcs @fine
    lsr
@fine:
    clc
    adc $8000+W_PAGE,y
    sta tp+1
    lda $8000+W_BANK,y
    sta $5115
    lda uu                      ; patterns shift half a repeat every 16 units
    and #64
    asl
    eor eyev
    sta veye
    lda $8000+W_LO,x
    sta sp_
    ldy kp0+1
    lda $8000+W_HI,x
    ora kvh-$80,y
    sta sp_+1
    CODEBANK 82
    ldx ra
    cpx #ROWMID
    bcs @lower
    lda botend
    cmp #ROWMID
    bcc :+
    lda #ROWMID
:   clc
    adc upper-ROW0,x
    tay
    lda wallt_lo,y
    sta jv
    lda wallt_hi,y
    sta jv+1
    ldx col
    jsr go
    ldx #ROWMID
@lower:
    cpx botend
    bcs @done
    lda lower-ROW0,x
    adc botend                  ; carry is clear
    tay
    lda wallb_lo,y
    sta jv
    lda wallb_hi,y
    sta jv+1
    ldx col
    jsr go
@done:
    lda #KAPPA_BANK
    sta $5114
    rts

; One tile (A) all the way from row X to botend-1.
const_rows:
    sta wtile
    CODEBANK 83
    cpx #ROWMID
    bcs @lower
    lda botend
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
@lower:
    cpx botend
    bcs @done
    lda lower-ROW0,x
    adc botend                  ; carry is clear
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
