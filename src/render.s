; The renderer: one ray per 8-pixel column, front to back, straight into tile numbers.
;
; Rows are kept as pages of the compose buffer (ROW0 = top of the view), so a row number
; can be stored straight into a pointer's high byte.

KAPPA_BANK = $80 | B_KAPPA
LOGS_BANK  = $80 | B_LOGS
SOLID      = 48                 ; first solid sector id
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

    lda #31
    sta col
@column:
    jsr column
    dec col
    bpl @column
    rts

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
    sta home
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
    .repeat 8, i
    sta ur + i*2 + 1
    .endrepeat
    txa
    lsr
    lsr
    lsr
    lsr
    ora #$90
    .repeat 8, i
    sta vr + i*2 + 1
    .endrepeat
    rts

; ---------------------------------------------------------------- one column

column:
    lda theta
    lsr
    lsr
    lsr
    lsr
    lsr
    ora #$80 | B_THETA
    sta $5114
    ldy col
    tya
    ora #32
    sta colx
    lda side,y
    clc
    adc combo0
    sta chrc
    clc
    adc #$80 | B_FLOOR
    sta fbank
    adc #B_CEIL - B_FLOOR
    sta tbank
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

octants:
    .word oct0, oct1, oct2, oct3, oct4, oct5, oct6, oct7

; Ray stepping. A holds the minor-axis fraction, Y the place in the map window. Lives in
; WRAM because the map reads are patched every frame.
.macro OCTANT name, ymaj, negx, negy
    .local ent, lp, mj, mc, mc2, far, done, majneg, minneg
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
    bcc far
    .else
    adc #23
    bcs far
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
far:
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

; A = scale + log height already added: screen y from one of the 512-entry tables.
.macro LOOKUP table
    tay
    bcs :+
    lda table,y
    bcc :++
:   lda table+256,y
:
.endmacro

; The ray moves from sector `cur` into `new` at scale `s`. Carry set: column finished.
event:
    ldx cur
    ldy new
    lda s
    cmp #S_FAR
    bcc last_haze
    cpy #SOLID
    bcc @open
    jmp last_wall
@open:
    lda #0
    sta wready
    lda fid,x
    cmp fid,y
    beq @floor_done
    jsr floor_to_here
    ldy new
    ldx cur
    lda fh,x
    cmp fh,y
    bcs @floor_done
    lda fh,y
    jsr project
    clc
    adc #THIN
    cmp boty
    bcs @floor_done
    sbc #THIN-1                 ; carry is clear
    jsr fill_riser
@floor_done:
    ldy new
    ldx cur
    lda cid,x
    cmp cid,y
    beq @ceil_done
    jsr ceil_to_here
    ldx new
    ldy cur
    lda ch,x
    cmp ch,y
    bcs @ceil_done
    jsr project
    cmp #THIN+1
    bcc @ceil_done
    sbc #THIN
    cmp topy
    beq @ceil_done
    bcc @ceil_done
    adc #THIN-1                 ; carry is set
    jsr fill_lintel
@ceil_done:
    lda new
    sta cur
    lda toprow
    cmp botend
    bcs @out
    lda topy
    cmp boty
@out:
    rts

last_haze:
    jsr floor_to_here
    ldx cur
    jsr ceil_to_here
    lda #0
    sta spal
    sta exv
    jsr resolve_top_flat
    jsr resolve_bot_flat
    ldx toprow
    cpx botend
    bcs @closed
    lda #0
    jsr const_rows
@closed:
    sec
    rts

last_wall:
    jsr floor_to_here
    ldx cur
    jsr ceil_to_here
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_top_wall
    jsr resolve_bot_wall
    ldx toprow
    cpx botend
    bcs @closed
    lda #0
    sta wready
    jsr wall_rows
@closed:
    sec
    rts

; X = cur. Runs its floor up to this crossing, if any of it is in the open.
floor_to_here:
    lda lf,x
    beq @out
    sta lh
    clc
    adc s
    LOOKUP expf
    cmp boty
    bcc fill_floor
@out:
    rts

ceil_to_here:
    lda lc,x
    beq @out
    sta lh
    clc
    adc s
    LOOKUP expc
    cmp topy
    beq @out
    bcc @out
    jmp fill_ceil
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

; Point the eight row tables at height class A (a page of $A000), then set the attribute.
.macro FLAT_PAGES ptrs, cache
    cmp cache
    beq :+
    sta cache
    clc
    .repeat 8, i
    sta ptrs + i*2 + 1
    .if i < 7
    adc #1
    .endif
    .endrepeat
    lda cache
:   and #16
    ora chrc
    ora spal
    sta exv
.endmacro

; A = screen y of the floor's far edge, X = cur, lh = its log height.
fill_floor:
    sta ny
    lda fpal,x
    sta spal
    jsr resolve_bot_flat
    lda ny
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
    lda fbank
    sta $5115
    lda uvbank
    sta $5114
    ldx col
    jsr go
    lda #KAPPA_BANK
    sta $5114
@none:
    lda #0
    beq leave_bot

; A = screen y of the step's top edge.
fill_riser:
    sta ny
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_bot_wall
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
    jsr wall_rows
    pla
    sta botend
@none:
    lda #8

; The new edge waits for whatever turns out to be above it. A = kind bit.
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
    tax
    and #7
    sta bpage
    txa
    and #$C0
    clc
    adc ny
    sta bsum
    lda spal
    sta bpal
    rts

fill_ceil:
    sta ny
    lda cpal,x
    sta spal
    jsr resolve_top_flat
    lda ny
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
    lda tbank
    sta $5115
    lda uvbank
    sta $5114
    ldx col
    jsr go
    lda #KAPPA_BANK
    sta $5114
@none:
    lda #0
    beq leave_top

fill_lintel:
    sta ny
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_top_wall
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
    jsr wall_rows
    lda botend
    sta toprow
    lda savend
    sta botend
@none:
    lda #16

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
    tax
    and #7
    sta tpage
    txa
    and #$C0
    clc
    adc ny
    sta tsum
    lda spal
    sta tpal
    rts

go: jmp (jv)

; ---------------------------------------------------------------- edges

; Draws rows X..lim-1 of a boundary. Y = edge set; page/sum describe its slope and place;
; above/below are the palettes on each side.
.macro EDGE_ROWS page, sum, pal_above, pal_below
    .local row, lower, put, done
    lda pf_bank,y
    sta $5115
    lda pf_page,y
    clc
    adc page
    sta ep+1
    lda pf_chr,y
    sta echr
    lda sum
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
    EDGE_ROWS bpage, bsum, spal, bpal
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
    EDGE_ROWS tpage, tsum, tpal, spal
none:
    rts
.endmacro

resolve_bot_flat: RESOLVE_BOT 0
resolve_bot_wall: RESOLVE_BOT 1
resolve_top_flat: RESOLVE_TOP 0
resolve_top_wall: RESOLVE_TOP 1

; ---------------------------------------------------------------- walls

; Everything about the wall face at this crossing, worked out at most once.
wall_surface:
    inc wready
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
@haveu:
    ldx kp0+1
    lda kvb-$80,x
    sta wsb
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
    sta wex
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
    sta wtile
    lda #0
    sta wtex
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
    ora #$80
    sta wbk
    lda uu                      ; patterns shift half a repeat every 16 units
    and #64
    asl
    eor eyev
    sta veye
    cpx #192
    bcc @near
    ldx #191
@near:
    txa
    asl
    asl
    asl
    and #$E0
    sta sp_
    txa
    lsr
    lsr
    lsr
    lsr
    lsr
    ldy kp0+1
    ora kvh-$80,y
    sta sp_+1
    lda #1
    sta wtex
    rts

; X = first row; the last is botend-1.
wall_rows:
    stx ra
    lda wready
    bne :+
    jsr wall_surface
:   lda wex
    sta exv
    lda wtex
    bne @textured
    ldx ra
    lda wtile
    jsr const_rows
    lda #KAPPA_BANK
    sta $5114
    rts
@textured:
    lda wsb
    sta $5114
    lda wbk
    sta $5115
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
