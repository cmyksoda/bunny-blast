; The renderer: one ray per 8-pixel column, front to back, straight into tile numbers.

KAPPA_BANK = $80 | B_KAPPA
LOGS_BANK  = $80 | B_LOGS
SOLID      = 48                 ; first solid sector id

MAPN = $7400                    ; cells, row by row
MAPT = MAPN + 576                    ; the same cells, column by column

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
    beq @below
    bcc @below
    tax
    lda logt,x
    bne @setf
@below:
    lda #0
@setf:
    sta lf,y
    lda ch,y
    sec
    sbc eye
    beq @above
    bcc @above
    tax
    lda logt,x
    bne @setc
@above:
    lda #0
@setc:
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
    tax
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
    sta t0
    clc
    adc #$80 | B_FLOOR
    sta fbank0
    lda t0
    clc
    adc #$80 | B_CEIL
    sta cbank0
    lda t0
    asl
    adc #C_FLAT
    sta chr0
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
    sta pu
    txa
    asl
    adc #$80
    rol
    asl
    adc #$80
    rol
    sta pvs
    lda theta
    clc
    adc #32
    asl
    rol
    rol
    and #1
    sta qa
    eor #1
    sta qb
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
    lda (p_rx),y
    sta rx
    lda (p_ry),y
    sta ry
    lda (p_oct),y
    tax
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
    lda #20
    sta botend
    lda #0
    sta topy
    sta toprow
    sta botp
    sta topp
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

; Scale, slope and ratio for the face just crossed. X = gridline counter.
.macro FACE axis, back, minor
    .local ok
    .if .xmatch(axis, x)
        .if back
            .if minor
            lda lxm+14,x
            .else
            lda lxm,x
            .endif
        .else
        lda lxp-1,x
        .endif
        clc
        adc lx
    .else
        .if back
            .if minor
            lda lym+14,x
            .else
            lda lym,x
            .endif
        .else
        lda lyp-1,x
        .endif
        clc
        adc ly
    .endif
    bcs ok
    lda #0
ok: sta s
    .if .xmatch(axis, x)
    lda rx
    sta rr
    lda kx
    .else
    lda ry
    sta rr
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

; The ray moves from sector `cur` into `new` at scale `s`. Carry set: column finished.
event:
    lda #0
    sta wready
    ldx cur
    lda lf,x
    beq @nofloor
    clc
    adc s
    tay
    bcs @f1
    lda expf,y
    jmp @f2
@f1:
    lda expf+256,y
@f2:
    cmp boty
    bcs @nofloor
    jsr fill_floor
    ldx cur
@nofloor:
    lda lc,x
    beq @noceil
    clc
    adc s
    tay
    bcs @c1
    lda expc,y
    jmp @c2
@c1:
    lda expc+256,y
@c2:
    cmp topy
    beq @noceil
    bcc @noceil
    jsr fill_ceil
@noceil:
    lda s
    cmp #S_FAR
    bcc @haze
    ldx new
    cpx #SOLID
    bcs @solid
    ldy cur
    lda fh,y
    cmp fh,x
    bcs @noriser
    lda fh,x
    jsr project
    cmp boty
    bcs @noriser
    jsr fill_riser
@noriser:
    ldx new
    ldy cur
    lda ch,x
    cmp ch,y
    bcs @nolintel
    jsr project
    cmp topy
    beq @nolintel
    bcc @nolintel
    jsr fill_lintel
@nolintel:
    lda new
    sta cur
    lda toprow
    cmp botend
    bcs @done
    lda topy
    cmp boty
@done:
    rts

@solid:
    jsr wall_surface
    jsr resolve_top
    jsr resolve_bot
    lda botend
    beq @closed
    tax
    dex
    lda toprow
    jsr wall_rows
@closed:
    sec
    rts

@haze:
    lda #0
    sta skind
    sta spal
    sta exv
    jsr resolve_top
    jsr resolve_bot
    lda botend
    beq @closed
    tax
    dex
    lda #0
    sta wtile
    lda toprow
    jsr const_rows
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
    tay
    bcs @f1
    lda expf,y
    rts
@f1:
    lda expf+256,y
    rts
@up:
    eor #$FF
    clc
    adc #1
    tay
    lda logt,y
    clc
    adc s
    tay
    bcs @c1
    lda expc,y
    rts
@c1:
    lda expc+256,y
    rts

; ---------------------------------------------------------------- fills

fill_floor:
    sta ny
    lda fpal,x
    sta spal
    lda #0
    sta skind
    jsr resolve_bot
    jsr boundary
    jsr rows_up
    bcs @none
    jsr floor_rows
@none:
    jmp leave_bot

fill_riser:
    sta ny
    jsr wall_surface
    jsr resolve_bot
    jsr boundary
    jsr rows_up
    bcs @none
    jsr wall_rows
@none:
    jmp leave_bot

fill_ceil:
    sta ny
    lda cpal,x
    sta spal
    lda #0
    sta skind
    jsr resolve_top
    jsr boundary
    jsr rows_down
    bcs @none
    jsr ceil_rows
@none:
    jmp leave_top

fill_lintel:
    sta ny
    jsr wall_surface
    jsr resolve_top
    jsr boundary
    jsr rows_down
    bcs @none
    jsr wall_rows
@none:
    jmp leave_top

; Rows the new boundary touches.
boundary:
    lda ny
    lsr
    tay
    lda (kp0),y
    sta nlo
    lda (kp1),y
    sta nhi
    lda (kp2),y
    sta nstep
    rts

; Whole rows between the boundary and the open bottom: A = first, X = last. Carry: none.
rows_up:
    ldx nhi
    inx
    cpx toprow
    bcs @a
    ldx toprow
@a: cpx botend
    bcs @none
    txa
    ldx botend
    dex
    sta botend
    clc
@none:
    rts

rows_down:
    ldx nlo
    cpx botend
    bcc @a
    ldx botend
@a: cpx toprow
    beq @none
    bcc @none
    dex
    lda toprow
    inx
    stx toprow
    dex
    clc
    rts
@none:
    sec
    rts

leave_bot:
    lda ny
    sta boty
    sta by
    lda nlo
    sta blo
    lda nstep
    sta bstep
    lda skind
    sta bk
    lda spal
    sta bpal
    ldy s
    lda fogl,y
    sta bfog
    lda #1
    sta botp
    rts

leave_top:
    lda ny
    sta topy
    sta ty_
    lda nhi
    sta thi
    lda nstep
    sta tstep
    lda skind
    sta tk
    lda spal
    sta tpal
    ldy s
    lda fogl,y
    sta tfog
    lda #1
    sta topp
    rts

; ---------------------------------------------------------------- edges

; The waiting bottom edge meets the surface above it.
resolve_bot:
    lda botp
    beq @out
    lda #0
    sta botp
    lda blo
    cmp toprow
    bcs @a
    lda toprow
@a: cmp botend
    bcs @out
    sta lim
    ldx botend
    dex
    sta botend
    lda bfog
    cmp #4
    bcs edge_haze
    lda skind                   ; above*8 + below*4 + fog
    asl
    adc bk
    asl
    asl
    adc bfog
    tay
    lda pf_chr,y
    ora spal
    sta ea
    lda pf_chr,y
    ora bpal
    sta eb
    lda by
    sta ey
    lda bstep
    jmp edge_rows
@out:
    rts

resolve_top:
    lda topp
    beq @out
    lda #0
    sta topp
    ldx thi
    inx
    cpx botend
    bcc @a
    ldx botend
@a: cpx toprow
    beq @out
    bcc @out
    lda toprow
    sta lim
    stx toprow
    dex
    lda tfog
    cmp #4
    bcs edge_haze
    lda tk
    asl
    adc skind
    asl
    asl
    adc tfog
    tay
    lda pf_chr,y
    ora tpal
    sta ea
    lda pf_chr,y
    ora spal
    sta eb
    lda ty_
    sta ey
    lda tstep
    jmp edge_rows
@out:
    rts

edge_haze:
    lda exv
    pha
    lda #0
    sta exv
    sta t2
@row:
    txa
    ora #$60
    sta rp+1
    sta rq+1
    ldy col
    lda #0
    sta (rp),y
    sta (rq),y
    dex
    bmi @out
    cpx lim
    bcs @row
@out:
    pla
    sta exv
    rts

; X = lowest row, lim = highest, Y = pair and fog, A = packed slope step.
edge_rows:
    sta estep
    and #7
    clc
    adc pf_page,y
    sta ep+1
    lda pf_bank,y
    sta $5115
    lda estep
    and #$C0
    clc
    adc ey
    clc
    adc rowoff,x
    sta idx
@row:
    tay
    txa
    ora #$60
    sta rp+1
    sta rq+1
    lda (ep),y
    ldy col
    sta (rp),y
    lda idx
    and #32
    beq @lower
    lda ea
    bne @put
@lower:
    lda eb
@put:
    sta (rq),y
    dex
    bmi @out
    cpx lim
    bcc @out
    lda idx
    adc #7
    sta idx
    jmp @row
@out:
    rts

; ---------------------------------------------------------------- floor and ceiling rows

; Floor offsets this column: ku and kv index the offset tables. A = log height.
.macro FLAT_SCALE
    clc
    adc #31
    sta t1
    ldx qa
    clc
    adc lx,x
    bcs :+
    lda #0
:   sta ku
    ldx qb
    lda t1
    clc
    adc lx,x
    bcs :+
    lda #0
:   sta kv
.endmacro

.macro SHOW_PAGES ptrs
    .repeat 8, i
    sta ptrs + i*2 + 1
    .if i < 7
    adc #1
    .endif
    .endrepeat
.endmacro

; A = first row, X = last row
floor_rows:
    sta ra
    stx rb
    ldy cur
    lda lf,y
    sta t2
    cpx #12
    bcs @textured
    jmp @plain
@textured:
    FLAT_SCALE
    lda t2
    lsr
    lsr
    lsr
    tay
    lda fhc,y
    ora #$A0
    cmp fbase
    beq @same
    sta fbase
    clc
    SHOW_PAGES fpf
@same:
    lda rx
    and #15
    sta t1
    asl
    adc chr0
    adc fhx,y
    ora spal
    sta exv
    lda t1
    clc
    adc fbank0
    sta $5115
    ; range: (first - 12) * 8 + last - 12
    lda ra
    sec
    sbc #12
    bcs @from
    lda #0
@from:
    asl
    asl
    asl
    adc rb
    sec
    sbc #12
    tay
    ldx col
    lda ry
    lsr
    bcs @back
    CODEBANK 82
    lda floorp_lo,y
    sta jv
    lda floorp_hi,y
    sta jv+1
    jsr go
    jmp @rest
@back:
    CODEBANK 83
    lda floorn_lo,y
    sta jv
    lda floorn_hi,y
    sta jv+1
    jsr go
@rest:
    lda ra
    cmp #12
    bcs @out
    ldx #11
    stx rb
@plain:
    ; the two rows under the horizon are too far for a pattern
    ldx rb
@prow:
    lda t2
    lsr
    lsr
    lsr
    cpx #11
    bcc @far
    ora #32
@far:
    tay
    lda plain,y
    jsr plain_tile
    dex
    cpx #10
    bcc @out
    cpx ra
    bcs @prow
@out:
    rts

plain_tile:
    pha
    txa
    ora #$60
    sta rp+1
    sta rq+1
    ldy col
    pla
    sta (rp),y
    lda spal
    sta (rq),y
    rts

go: jmp (jv)

ceil_rows:
    sta ra
    stx rb
    ldy cur
    lda lc,y
    sta t2
    lda ra
    cmp #8
    bcc @textured
    jmp @plain
@textured:
    lda t2
    FLAT_SCALE
    lda t2
    lsr
    lsr
    lsr
    tay
    lda chc,y
    ora #$A0
    cmp cbase
    beq @same
    sta cbase
    clc
    SHOW_PAGES fpc
@same:
    lda rx
    and #15
    sta t1
    asl
    adc chr0
    adc chx,y
    ora spal
    sta exv
    lda t1
    clc
    adc cbank0
    sta $5115
    ; rows count from the horizon: (7 - last) * 8 + 7 - first
    lda #7
    sec
    sbc rb
    bcs @from
    lda #0
@from:
    asl
    asl
    asl
    adc #7
    sec
    sbc ra
    tay
    ldx col
    lda ry
    lsr
    bcs @back
    CODEBANK 84
    lda ceilp_lo,y
    sta jv
    lda ceilp_hi,y
    sta jv+1
    jsr go
    jmp @rest
@back:
    CODEBANK 85
    lda ceiln_lo,y
    sta jv
    lda ceiln_hi,y
    sta jv+1
    jsr go
@rest:
    lda rb
    cmp #8
    bcc @out
    lda #8
    sta ra
@plain:
    ldx ra
@prow:
    lda t2
    lsr
    lsr
    lsr
    cpx #9
    bcs @near
    ora #32
@near:
    tay
    lda plain,y
    jsr plain_tile
    inx
    cpx #10
    bcs @out
    cpx rb
    bcc @prow
    beq @prow
@out:
    rts

; ---------------------------------------------------------------- walls

; Everything about the wall face at this crossing, worked out at most once.
wall_surface:
    lda #1
    sta skind
    ldx new
    lda rpal,x
    sta spal
    lda wready
    beq @work
    rts
@work:
    inc wready
    lda umode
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
    lda #LOGS_BANK
    sta $5114
    ldx new
    lda rr
    and #$F0
    clc
    adc rpat,x
    ldy s
    adc sc16,y
    tay                         ; wall index
    lda rpal,x
    ora $8000 + P_WCHR*256,y
    sta wex
    ldx uu
    lda u2pg,x
    sta pg+1
    cpy #48
    bcs @textured
    lda (pg),y
    sta wtile
    lda #0
    sta wtex
    beq @done
@textured:
    lda (pg),y
    sta tp+1
    lda $8000 + P_WBANK*256,y
    ora #$80
    sta wbk
    lda uu                      ; patterns shift half a repeat every 16 units
    and #64
    asl
    eor eyev
    sta veye
    lda kp0+1
    and #31
    tax
    lda s
    cmp #192
    bcc @near
    lda #191
@near:
    tay
    asl
    asl
    asl
    and #$E0
    sta sp_
    tya
    lsr
    lsr
    lsr
    lsr
    lsr
    ora kvh,x
    sta sp_+1
    lda kvb,x
    sta wsb
    lda #1
    sta wtex
@done:
    lda #KAPPA_BANK
    sta $5114
    rts

; A = first row, X = last row
wall_rows:
    ldy wex
    sty exv
    ldy wtex
    bne wall_textured
const_rows:
    sta ra
    stx rb
    cpx ra
    bcc @out
    CODEBANK 81
    ldy ra
    cpy #10
    bcs @lower
    lda rb
    cmp #10
    bcc @b
    lda #9
@b: clc
    adc mul10,y
    tay
    lda constt_lo,y
    sta jv
    lda constt_hi,y
    sta jv+1
    ldx col
    lda wtile
    jsr go
    ldy #10
@lower:
    lda rb
    sec
    sbc #10
    bcc @out
    clc
    adc mul10-10,y
    tay
    lda constb_lo,y
    sta jv
    lda constb_hi,y
    sta jv+1
    ldx col
    lda wtile
    jmp (jv)
@out:
    rts

wall_textured:
    sta ra
    stx rb
    cpx ra
    bcc @out
    lda wsb
    sta $5114
    lda wbk
    sta $5115
    CODEBANK 80
    ldy ra
    cpy #10
    bcs @lower
    lda rb
    cmp #10
    bcc @b
    lda #9
@b: clc
    adc mul10,y
    tay
    lda wallt_lo,y
    sta jv
    lda wallt_hi,y
    sta jv+1
    ldx col
    jsr go
    ldy #10
@lower:
    lda rb
    sec
    sbc #10
    bcc @back
    clc
    adc mul10-10,y
    tay
    lda wallb_lo,y
    sta jv
    lda wallb_hi,y
    sta jv+1
    ldx col
    jsr go
@back:
    lda #KAPPA_BANK
    sta $5114
@out:
    rts
