; The renderer: one ray per 8-pixel column, front to back, straight into tile numbers.
;
; Rows are kept as pages of the compose buffer (ROW0 = top of the view), so a row number
; can be stored straight into a pointer's high byte.

STEPS_BANK = $80 | B_STEPS      ; what $8000 shows unless something else is being looked up
LOGS_BANK  = $80 | B_LOGS
P_M        = 32                 ; places of a view angle's tables in their page, beside the baker's
P_LU       = 192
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
skyend     = $61C0              ; first row under the sky, 0 if the view doesn't begin with it

; The last slanted wall
wslant     = $6340              ; how the view is turned to it,
wscale     = $6341              ; its scale and place along the cell,
wplace     = $6342
smid       = $6343              ; and what is halfway to this one's
umid       = $6344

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
    ora #$A0
    sta p_oct+1
    sta p_m+1
    sta p_lx+1
    sta p_ly+1
    sta p_lu+1
    sta p_lv+1
    sta col_oct+2
    sta col_m+2
    sta col_lx+2
    sta col_ly+2
    sta col_kx+2
    sta col_ky+2
    sta col_lu+2
    sta col_lv+2

    CODEBANK STRIPS_BANK
    jsr gridlines
    lda #STEPS_BANK
    sta $5114
    lda posed
    bne :+
    jsr shut_doors
    beq :++
:   lda eye                     ; the eye and all doors are where they were: so is the rest
    cmp pose+5
    beq :++
:   jsr heights
:   jsr aim_windows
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
    lda theta                   ; the sky goes by the view's angle alone
    and #63
    tay
    lda skyfirst,y
    clc
    adc #<skywrap
    sta skyline
    lda #>skywrap
    adc #0
    sta skyline+1
    lda skyphase,y
    sta skyturn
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
    ldx home
    lda full,x
    eor #FULL
    and #FULL
    sta mixhome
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
    sta skyend+COL_FIRST+c
    sta VEIL+COL_FIRST+c
    sta FAR_VEIL+COL_FIRST+c
    .endrepeat
    ; Every other column first, and those between two that show the same wall
    lda #COLUMNS_ODD
    sta left
    lda #COL_LAST-1
    sta col
    lda #$80
    sta again
@even:
    jsr column
    bit again
    bmi :+
    jsr between
    lda #$80
    sta again
:   lda col
    sec
    sbc #2
    sta col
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
    cpx #TICKS*3-3
    bcs :+
    inx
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
    lda #NOLINE
    sta blo
    lda #0
    sta tend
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
    lda #ROWEND
    sta botend
    lda floorcur-1,y
    and #CUT-1                  ; the sector
    tay
    sty cur
    lda lf,y
    sta lh
    ldy col
    lda floorcur-1,y
    bmi :+
    ldy cur
    stx botend
    jsr lone_rows
    jmp @ceiling
:   pha
    txa                         ; the ceiling is done as far as this floor goes,
    eor #$FF
    clc
    adc #ROW0 + ROWEND + 1
    sta toprow
    pla
    pha
    and #MIRRORED | LINED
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
    lda skyend-1,y
    beq :+
    sta rend
    lda #ROW0
    sta toprow
    jmp sky_rows
:   lda colceil-1,y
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
    sta $5115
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
    ldy nsec
    dey
@next:
    lda eye
    sec
    sbc fh,y
    bcs :+
    lda #0
:   tax
    lda logt,x
    sta lf,y
    lda fpal,y
    cpx #STRIP_EYE
    beq @usual
    sta fflat,y
    lda #ROOFED
    bne @ceiling
@usual:                         ; water has tiles for this height only
    lda rpat,y
    asl                         ; WATERY
    lda fpal,y
    bcc :+
    ora #TWIN
:   sta fflat,y
    lda #FULL | ROOFED
@ceiling:
    sta full,y
    lda ch,y
    sec
    sbc eye
    bcs :+
    lda #0
:   tax
    lda logt,x
    sta lc,y
    cpx #STRIP_TALL - STRIP_EYE
    bne @other
    lda rpat,y
    and #OUTSIDE
    beq @known
@other:
    lda #0
    sta full,y
@known:
    dey
    bpl @next
    rts

; `nowfid`: a shut door is a wall. Leaves Z set.
shut_doors:
    ldx nsec
    dex
@next:
    lda ch,x
    cmp fh,x
    beq @shut
    lda fid,x
    bpl :+
@shut:
    lda #$80
:   sta nowfid,x
    dex
    bpl @next
    lda #0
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

; The two reads of an octant look at the same window, BACK cells before t0/t1.
.macro PATCH octant, back
    lda t0
    .if back
    sec
    sbc #back
    .endif
    sta .ident(.concat(octant, "_a"))+1
    sta .ident(.concat(octant, "_b"))+1
    lda t1
    .if back
    sbc #0
    .endif
    sta .ident(.concat(octant, "_a"))+2
    sta .ident(.concat(octant, "_b"))+2
.endmacro

aim_windows:
    AIM px+1, py+1, MAPN
    PATCH "oct0", 0
    PATCH "oct1", 23
    PATCH "oct2", 216
    PATCH "oct3", 239
    AIM py+1, px+1, MAPT
    PATCH "oct4", 0
    PATCH "oct6", 23
    PATCH "oct5", 216
    PATCH "oct7", 239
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

.segment "RAYCODE"
; Here because its tables' pages are filled in for every picture.
column:
    lda thbank
    sta $5115
    ldy col
    tya
    ora #32
    sta colx
col_m:
    lda $A000 + P_M,y
    sta m
col_lx:
    lda $A000 + T_LX,y
    sta lx
col_ly:
    lda $A000 + T_LX + 32,y
    sta ly
col_kx:
    lda $A000 + T_KX,y
    sta kx
col_ky:
    lda $A000 + T_KX + 32,y
    sta ky
col_lu:
    lda $A000 + P_LU,y
    sta lu
col_lv:
    lda $A000 + P_LU + 32,y
    sta lv
col_oct:
    lda $A000,y
    cmp octv
    beq :+                      ; most columns look the same way as the one before
    jsr new_octant
:   lda home
    sta cur
    lda #160
    sta boty
    lda #ROWEND
    sta botend
    sta floortop,y
    sta exact,y
    lda #ROW0
    sta toprow
    lda #ROWMID
    sta lowest
    lda #NOLINE
    sta blo
    lda #0
    sta topy
    sta tend
    sta colnew,y
    sta colceil,y
    lda mixhome
    sta mixed
    jmp (raycode)
.segment "CODE"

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
    rts

octants:
    .word oct0, oct1, oct2, oct3, oct4, oct5, oct6, oct7

; Ray stepping. A holds what is left of the cell across the ray's main axis, Y the place in the map
; window. Lives in WRAM because the map reads are patched every frame.
.macro OCTANT name, ymaj, negx, negy
    .local ent, lp, mj, mc, mc2, beyond, done, majneg, minneg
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
    .if ymaj
        .if negx
        lda fxp
        .else
        lda fxm
        .endif
    .else
        .if negy
        lda fyp
        .else
        lda fym
        .endif
    .endif
    sec
    sbc $5206
    ldx homec
    bpl ent
    sty my
    jsr home_ray
    bvc :+
    rts
:   ldy #majneg*23 + minneg*216
    jmp ent
lp: sbc m                       ; carry is set
ent:
    bcc mc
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
    sec
    sbc m
    bcs mj
mc: sta acc                     ; crossed a minor gridline on the way; carry is clear
    tya
    .if minneg
    sbc #23
    bcc beyond
    .else
    adc #24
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
    ldx kx
    .else
    ldx ky
    .endif
    stx kface
    ldy #0
    sty s
    sty new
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
    tay
    .if .xmatch(axis, x)
    ldx kx
    .else
    ldx ky
    .endif
    stx kface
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
    eor #$FF
    sec
    sbc m
    dex
    bne :++
:   lda acc
    eor #$FF
:   sta near
    stx near+1
    CODEBANK 91
    jsr enter_cut
    CODEBANK DRAW_BANK
    bcs to_event
    lda new
    cmp cur
    beq cut_line
    ldx kface
    ldy s
    jsr event
    bcc cut_line
    rts
cut_line:
    lda into
    bpl :+
    clc                         ; missed
    rts
:   CODEBANK 91
    jsr slant_face
    CODEBANK DRAW_BANK
to_event:
    ldx kface
    ldy s
    jmp event

; A ray that starts in a cut cell. A and carry = what is left across when it leaves; both are kept.
; Overflow set: column finished.
home_ray:
    eor #$FF
    sta acc
    lda #0
    rol
    eor #1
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
    eor #1
    lsr
    lda acc
    eor #$FF
    clv
    rts
@done:
    bit @done-1                 ; an RTS has bit 6 set
    rts

; Ends the routine it is in. Entries of the floor and ceiling code, by the ninth bits of `ku` and `kv`
.macro DRAW_FLAT variant
    jsr FLATCODE + variant * 15
    CODEBANK DRAW_BANK
    rts
.endmacro

; In `floorcur`, above the sector
MIRRORED = $80                  ; the ceiling mirrors the floor
LINED    = $40                  ; and its last row may show a line

; Floor rows from X to botend-1 of the floor `lh` below the eye; then X is botend. While nothing else
; was drawn, a ceiling as far over the eye mirrors them, so both are drawn at once, all but one row:
; its line may round to another row than this floor's. Shows other banks, so it can't live in DRAW.
floor_rows:
    lda botend
    stx botend
    cmp #ROWEND
    bne short_floor
whole_floor:                    ; the same when that is all the way down, and botend is set
    ldy cur
    lda full,y
    bpl lone_rows
    lda toprow
    cmp #ROW0
    bne lone_rows
    lda tend
    bne lone_rows
    txa
    eor #$FF
    clc
    adc #ROW0 + ROWEND
    sta toprow
    lda #MIRRORED | LINED
    bne both_rows
short_floor:
    sbc #ROWMID                 ; carry is clear
    sta flast
    ldy cur
    lda fflat,y
    sta spal
    ldy lh
    lda fplaces,y
    ora col
    sta fplace
    lda vbank
    sta $5115
    lda fbank
    jmp early_flat

; Floor rows from X to the end of the view without the ceiling. Y = `cur`; X is `botend`, too.
lone_rows:
    txa
    ldx col                     ; for a column that may have to borrow this one's wall
    sta floortop,x
    tya
    sta floorcur,x
    lda fflat,y
    sta spal
    ldy lh
    lda fplaces,y
    ora col
    sta fplace
    lda vbank
    sta $5115
    lda fbank
    ldx botend
    jmp full_flat

; The same and the ceiling rows that mirror them. A = how, for `floorcur`
both_rows:
    ldy cur
    ora cur
    sta t0
    txa
    ldx col
    sta floortop,x
    lda t0
    sta floorcur,x
    lda fflat,y
    sta spal
    eor cpal,y
    sta cflip
    lda lf,y
    sta lh
    tay
    lda fplaces,y
    ora col
    sta fplace
    lda vbank
    sta $5115
    lda floortop,x
    tax
    lda tbank

; X = first row, Y = `lh`, A = bank
full_flat:
    sta cbank
    sta $5116
    tya
    clc
    adc lu
    sta ku
    bcc @u0
    tya
    clc
    adc lv
    sta kv
    bcc @v0
    DRAW_FLAT 3
@v0:
    DRAW_FLAT 2
@u0:
    tya
    adc lv
    sta kv
    bcs @v1
    DRAW_FLAT 0
@v1:
    DRAW_FLAT 1

; Ceiling rows from toprow to rend-1, where the open rows begin then
ceil_rows:
    ldx rend
    ldy lh
    lda fplaces,y
    ora col
    sta fplace
    lda vbank
    sta $5115
    lda toprow
    stx toprow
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
    DRAW_FLAT 4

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

; ---------------------------------------------------------------- lines across a column

; What is on one side of a line is known when the ray crosses it. It waits until the other side is, too,
; with everything its tiles need: floor lines at `boty`, ceiling lines at `topy`.
NOLINE = $FF                    ; in `blo`: none waits. In `tend` that is 0
FLOOR  = 0                      ; the first set, before the baker's others

; Rows X to END-1 of a line, NEAR side below or above: where its tiles are, its height, and the palette
; and tile set of that side. The other side's palette is PAL, its tile set in table CHR at SET.
; Carry must be clear.
.macro LINE_ROWS near, line, place, at, nearpal, pal, chr, set, end
    .local row, near_side, put
row:
    lda place
    adc rowneg-ROW0,x
    tay
    lda (line),y
    stx rp+1
    ldy col
    sta (rp),y
    txa
    ldy at
    cmp splitof,y
    .if .xmatch(near, below)
    bcs near_side
    .else
    bcc near_side
    .endif
    lda pal
    ldy set
    ora chr,y
    .if .xmatch(near, below)
    bcc put
    .else
    bcs put
    .endif
near_side:
    lda nearpal
put:
    ldy colx
    sta (rp),y
    inx
    cpx end
    bcc row
.endmacro

; The waiting line meets what is drawn next, whose palette is PAL. X = the row after its last one then.
; With a KIND, it is one of this face that was just set up.
.macro MEET_BOT pal, kind
    .local inside, met
    ldx blo
    cpx lowest
    bcs inside
    .if .not .xmatch(pal, spal)
    lda pal
    sta spal
    .endif
    .ifnblank kind
    lda edist
    clc
    adc #kind*DISTS
    sta bset
    .endif
    jsr meet_bot_slow
    jmp met
inside:
    cpx botend
    bcs met
    .ifblank kind
    ldy bset
    lda lowbank,y
    sta $5115
    LINE_ROWS below, bline, bplace, boty, bpal, pal, lowchr, bset, botend
    .else
    ldy edist
    lda lowbank+kind*DISTS,y
    sta $5115
    LINE_ROWS below, bline, bplace, boty, bpal, pal, lowchr+kind*DISTS, edist, botend
    .endif
    lda blo
    sta botend
met:
.endmacro
.macro MEET_TOP pal, kind
    .local fits, high, met
    lda tend
    cmp botend
    bcc fits
    lda botend
    sta tend
fits:
    cmp #ROWMID+1
    bcc high
    .if .not .xmatch(pal, spal)
    lda pal
    sta spal
    .endif
    .ifnblank kind
    lda edist
    clc
    adc #kind*DISTS
    sta tset
    .endif
    jsr meet_top_slow
    jmp met
high:
    ldx toprow
    cpx tend
    bcs met
    .ifblank kind
    ldy tset
    lda highbank,y
    sta $5115
    LINE_ROWS above, tline, tplace, topy, tpal, pal, highchr, tset, tend
    .else
    ldy edist
    lda highbank+kind*DISTS,y
    sta $5115
    LINE_ROWS above, tline, tplace, topy, tpal, pal, highchr+kind*DISTS, edist, tend
    .endif
    stx toprow
met:
.endmacro

; A = height of a floor line of KIND: sets it up to wait, with `spal` below it. X = the row after its
; last one. UP and DOWN: how much further such lines reach when they are far away. Goes to HIDDEN
; if no open row is left below it for sure.
.macro BOT_LINE kind, up, down, hidden
    .local far, done
    sta boty
    lsr
    lsr
    tay
    lda (kp),y
    tay
    ldx edist
    cpx #FAR_DIST
    bcs far
    .if kind
    txa
    adc #kind*DISTS
    tax
    .endif
    jsr near_bot
    jmp done
far:
    lda gentle,y
    tay
    lda lowpage+kind*DISTS,x    ; one less than the page, for the carry
    adc risepage,y
    sta bline+1
    .if kind = FLOOR
    stx bset
    .elseif kind <> BASE        ; that one meets its wall at once
    txa
    adc #kind*DISTS
    sta bset
    .endif
    lda spal
    ora lowchr+kind*DISTS,x
    sta bpal
    lda boty
    adc firstadd,y              ; one more than half the rise
    tax
    lda rowof-1-up,x
    sta blo
    lda boty
    adc riseat,y
    sta bplace
    .ifnblank hidden
    ldx blo
    inx
    cpx botend
    bcs hidden
    .endif
    clc
    lda boty
    adc lastadd,y
    tay
    ldx rowof+down,y
    inx
done:
.endmacro

; The same for a ceiling line that meets its wall at once, with `spal` above it: A = the row it begins
; in. It is never far down.
.macro TOP_LINE kind, up, down
    .local far, done
    sta topy
    lsr
    lsr
    tay
    lda (kp),y
    tay
    ldx edist
    cpx #FAR_DIST
    bcs far
    txa
    adc #kind*DISTS
    tax
    jsr near_top
    jmp done
far:
    lda gentle,y
    tay
    lda spal
    ora highchr+kind*DISTS,x
    sta tpal
    lda topy
    adc lastadd,y               ; and one for the carry
    sta tend
    lda highpage+kind*DISTS,x
    adc risepage,y
    sta tline+1
    ldx tend
    lda rowof+down+7,x          ; the next row
    sta tend
    lda topy
    adc riseat,y
    sta tplace
    clc
    lda topy
    adc firstadd,y
    tay
    lda rowof-1-up,y
done:
.endmacro

; Only the tables they use have to be in the drawing bank.
.segment "CODE"

; The same for the line at `boty` with rise Y and set X, however near. Carry must be clear.
near_bot:
    stx bset
    lda spal
    ora lowchr,x
    sta bpal
    lda boty
    adc lastadd,y
    adc reachdown,x
    sta t0
    lda boty
    adc firstadd,y
    sbc reachup,x
    sta blo
    lda lowpage,x               ; carry is set
    adc risepage,y
    sta bline+1
    lda boty
    adc riseat,y
    sta bplace
    ldy blo
    lda rowof,y
    sta blo
    ldy t0
    ldx rowof,y
    inx
    rts

; Any floor line, of set X at height A
bot_line:
    sta boty
    jsr rise_at
    jmp near_bot

; Ceiling lines, the same way: `spal` is above them, and A = the first row.
near_top:
    stx tset
    lda spal
    ora highchr,x
    sta tpal
    lda highpage,x
    adc risepage,y
    sta tline+1
    lda topy
    adc lastadd,y
    adc reachdown,x
    sta tend
    lda topy
    adc firstadd,y
    sbc reachup,x
    sta t0
    clc
    lda topy
    adc riseat,y
    sta tplace
    ldy tend
    ldx rowof,y
    inx
    stx tend
    ldy t0
    lda rowof,y
    rts
top_line:
    sta topy
    jsr rise_at
    jmp near_top

; Y = the rise of a line at height A. Keeps X, clears carry.
rise_at:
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
:   rts

; The waiting lines meet what is drawn next, whose palette is spal.
resolve_bot:
    MEET_BOT spal
    rts
resolve_top:
    MEET_TOP spal
    rts

; The same if something hides its upper end, or if it begins above the horizon: each half of the screen
; has its own tiles, and those above aren't what it was set up with.
meet_bot_slow:
    cpx toprow
    bcs :+
    ldx toprow
:   cpx botend
    bcc :+
    rts
:   stx t0
    cpx #ROWMID
    bcs bot_below
    lda botend
    cmp #ROWMID+1
    bcc :+
    lda #ROWMID
:   sta lim
    ldy bset
    lda highbank,y
    sta $5115
    lda bpal
    and #$C0
    ora highchr,y
    sta t1
    lda bline+1
    clc
    sbc lowpage,y
    clc
    adc highpage,y
    sta jv+1
    lda #0
    sta jv
    LINE_ROWS below, jv, bplace, boty, t1, spal, highchr, bset, lim
    cpx botend
    bcs bot_done
bot_below:
    ldy bset
    lda lowbank,y
    sta $5115
    clc
    LINE_ROWS below, bline, bplace, boty, bpal, spal, lowchr, bset, botend
bot_done:
    lda t0
    sta botend
    rts

; The same for a ceiling line that ends below the horizon
meet_top_slow:
    ldx toprow
    cpx tend
    bcc :+
    rts
:   cpx #ROWMID
    bcs top_below
    lda #ROWMID
    sta lim
    ldy tset
    lda highbank,y
    sta $5115
    LINE_ROWS above, tline, tplace, topy, tpal, spal, highchr, tset, lim
top_below:
    ldy tset
    lda lowbank,y
    sta $5115
    lda tpal
    and #$C0
    ora lowchr,y
    sta t1
    lda tline+1
    sec
    sbc highpage,y
    adc lowpage,y               ; one less than the page, for the carry
    sta jv+1
    lda #0
    sta jv
    LINE_ROWS above, jv, tplace, topy, t1, spal, lowchr, tset, tend
    stx toprow
    stx lowest
    rts

; ---------------------------------------------------------------- crossings

.segment "DRAW"

; Where some crossings go on
at_solid:
    cpy #CUT
    bcs at_cut
at_wall:
    jmp last_wall
at_far:
    ldy new
    cpy #CUT
    bcs at_cut
    jmp last_haze
at_cut:
    jmp cut_cell
same_floor:
    jmp floor_done
near_floor:
    lda expf,y
    sec
    bcs floor_line
to_riser:
    jmp riser
to_step:
    jmp step_up
to_ceiling:
    jmp ceiling_line
hidden_floor:                   ; the floor's far end is out of sight
    ldy new
    lda fh,x
    cmp fh,y
    bcc to_step
    lda cid,x
    cmp cid,y
    bne to_ceiling
    sty cur                     ; nothing shows of this crossing
    lda full,y
    bmi :+
    lda #1
    sta mixed
:   clc
    rts

; The ray moves from sector `cur` into the cell or sector `new` at scale `s`, in Y as well, through a
; face of slope class `kface`, in X as well. Carry set: column finished.
event:
    lda steplo,x
    sta kp
    lda stephi,x
    sta kp+1
    cpy #S_FAR
    bcc at_far
    lda distof,y
    sta edist
    ldx cur
    ldy new
    cpy #SOLID
    bcs at_solid
    lda nowfid,y
    bmi at_wall                 ; a shut door
    cmp nowfid,x
    beq same_floor
    lda lf,x
    beq to_riser
    sta lh
    clc
    adc s
    tay
    bcc near_floor
    lda expf+256,y
floor_line:                     ; carry is set
    sta ny
    adc #THIN-1
    cmp boty
    bcs hidden_floor
    lda fpal,x
    sta spal
    MEET_BOT spal
    lda ny
    BOT_LINE FLOOR, 1, 0
    cpx toprow
    bcs :+
    ldx toprow
:   cpx botend
    bcs riser
    jsr floor_rows
riser:
    ldx cur
    ldy new
    lda fh,x
    cmp fh,y
    bcc step_up
floor_done:
    ldy new
    ldx cur
    lda cid,x
    cmp cid,y
    bne ceilings
ceil_done:
    sty cur
    lda full,y
    bmi :+
    lda #1
    sta mixed
:   lda toprow
    cmp botend
    bcs full_column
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
    lda tend
    beq full_column
    lda blo
    bmi full_column
    lda tpal
    and #$C0
    sta spal
    jsr resolve_bot
    lda bpal
    and #$C0
    sta spal
    jsr resolve_top
full_column:                    ; nothing beyond this shows
    ldy col
    lda s
    sta zbuf,y
    sec
    rts

ceilings:
    jmp ceiling_line

step_near:
    lda expf,y
    sec
    bcs step_line
step_high:                      ; as high as the eye, or higher
    lda fh,y
    jsr project
    sec
    bcs step_line

; Does the step up to `new` show?
step_up:
    lda lf,y
    beq step_high
    adc s
    tay
    bcc step_near
    lda expf+256,y
step_line:                      ; carry is set
    sta stepy
    adc #THIN-1
    cmp boty
    bcc :+
    jmp floor_done
:   ldy new
    lda rpal,y
    sta spal
    MEET_BOT spal
    lda topy
    cmp stepy
    bcs closed
    lda stepy
    BOT_LINE NOSING, 0, 2, step_done
    cpx toprow
    bcs :+
    ldx toprow
:   cpx botend
    bcs step_done
    lda botend
    sta rend
    stx botend
    jsr side_rows
step_done:
    jmp floor_done
closed:                         ; it goes up past all that is still open
    jsr resolve_top
    lda botend
    sta rend
    ldx toprow
    cpx rend
    bcs :+
    jsr side_rows
:   jmp full_column

ceiling_line:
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
    ; Does a lintel or a door hang down there?
    ldy new
    ldx cur
    lda ch,y
    cmp ch,x
    bcs @done
    jsr project
    cmp #160
    bcc :+
    lda #159
:   sta stepy
    lda topy
    clc
    adc #THIN
    cmp stepy
    bcs @done
    ldx new
    lda rpal,x
    sta spal
    jsr resolve_top
    lda edist
    clc
    adc #LINTEL*DISTS
    tax
    lda stepy
    jsr top_line
    cmp botend
    bcc :+
    lda botend
:   sta rend
    ldx toprow
    cpx rend
    bcs @done
    sta toprow
    cmp #ROWMID
    bcc :+
    sta lowest
:   jsr side_rows
@done:
    ldy new
    jmp ceil_done

; Ceiling of sector X from the open top down to a new line at `ny`. A = the line's set for distance 0.
fill_ceil:
    pha
    lda cpal,x
    sta spal
    jsr resolve_top
    pla
    clc
    adc edist
    tax
    lda ny
    jsr top_line
; Rows of ceiling or sky down to A-1, as far as they are open
ceil_to:
    cmp botend
    bcc :+
    lda botend
:   sta rend
    cmp toprow
    beq :+
    bcc :+
    ldy cur
    lda rpat,y
    and #OUTSIDE
    bne sky_rows
    jmp ceil_rows
:   rts

; The same for the sky. Its rows are drawn from the last one up.
sky_rows:
    lda #$80 | B_SKY
    sta $5115
    ldy col
    lda (skyline),y
    clc
    adc skyturn
    tay
    lda toprow
    cmp #ROW0
    bne @lower
    ldx rend
    stx toprow
    lda skyrow_lo-ROW0-1,x
    sta jv
    lda skyrow_hi-ROW0-1,x
    sta jv+1
    txa
    ldx col
    sta skyend,x
    jmp (jv)
@lower:                         ; something hangs in front of its top
    sta rp+1
    eor #ROW0 ^ $A0             ; its page in the picture of the sky: row numbers fit in 5 bits
    sta jv+1
    lda #0
    sta jv
    sty idx
:   ldy idx
    lda (jv),y
    ldy col
    sta (rp),y
    lda jv+1
    pha
    clc
    adc #ROWMID-ROW0
    sta jv+1
    ldy idx
    lda (jv),y
    ldy colx
    sta (rp),y
    pla
    clc
    adc #1
    sta jv+1
    inc rp+1
    lda rp+1
    cmp rend
    bcc :-
    sta toprow
    bcs sky_done
    .repeat ROWMID - ROW0, n
.ident(.sprintf("skyrow%d", ROWMID - ROW0 - 1 - n)):
    lda $A000 + (ROWMID - ROW0 - 1 - n)*256,y
    sta 256*(ROWMID - 1 - n),x
    lda $A000 + (2*(ROWMID - ROW0) - 1 - n)*256,y
    sta 256*(ROWMID - 1 - n) + 32,x
    .endrepeat
sky_done:
    rts
skyrow_lo:
    .repeat ROWMID - ROW0, r
    .byte <.ident(.sprintf("skyrow%d", r))
    .endrepeat
skyrow_hi:
    .repeat ROWMID - ROW0, r
    .byte >.ident(.sprintf("skyrow%d", r))
    .endrepeat

last_haze:
    lda #DISTS-1
    sta edist
    ldy col
    lda #0
    sta zbuf,y
    ldx cur
    ldy lf,x
    beq @nofloor
    sty lh
    lda expf,y
    cmp boty
    bcs @nofloor
    sta ny
    lda fpal,x
    sta spal
    jsr resolve_bot
    lda ny
    ldx #FLOOR*DISTS + DISTS-1
    jsr bot_line
    cpx toprow
    bcs :+
    ldx toprow
:   cpx botend
    bcs @nofloor
    jsr floor_rows
@nofloor:
    lda #0
    sta spal
    jsr resolve_bot
    ldx cur
    lda rpat,x
    and #OUTSIDE
    bne @outside
    ldy lc,x
    beq @noceil
    sty lh
    lda expc,y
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
@noceil:
    lda #0
    sta spal
    jsr resolve_top
    lda #C_MISC
    sta exv
    lda botend
    sta rend
    ldx toprow
    cpx rend
    bcs :+
    lda #0
    jsr const_rows
:   sec
    rts

no_floor:
    lda wpal
    sta spal
    jmp resolve_bot

; Low byte of `wdp` for a wall along one of the map's axes, and the high one in A
.macro LEAN_OF_AXIS
    lda octn                    ; which way the wall runs
    cmp #8
    lda #0
    rol
    eor wmode
    tax
    lda leanlo,x
    sta wdp
    lda leanhi,x
.endmacro

; Ceiling line at a wall, if one shows, or on to NONE. A = its first row.
.macro CEIL_LINE none
    ldx cur
    lda lc,x
    beq none
    sta lh
    clc
    adc s
    LOOKUP expc
    cmp topy
    beq none
    bcc none
    sta ny
    lda cpal,x
    sta spal
    lda tend
    beq :+
    jsr resolve_top
:   lda ny
    TOP_LINE MOLDING, 0, 2
.endmacro

; Floor up to the wall `new` and the wall's base, then the same from above. What is left between toprow
; and botend is the wall's.
wall_floor:
    ldx new
    lda rpal,x
    sta wpal
    ldx cur
    lda lf,x
    beq no_floor
    sta lh
    clc
    adc s
    LOOKUP expf
    cmp boty
    bcs no_floor
    sta ny
    lda fpal,x
    sta spal
    MEET_BOT spal
    lda ny
    BOT_LINE BASE, 2, 0
    cpx toprow
    bcs :+
    ldx toprow
:   cpx botend
    bcs wall_met
    jsr floor_rows
wall_met:
    MEET_BOT wpal, BASE
    rts

ceil_met:
    lda wpal
    sta spal
    jmp resolve_top
wall_ceil:
    CEIL_LINE ceil_met
ceil_end:
    jsr ceil_to
    MEET_TOP wpal, MOLDING
    rts

.segment "CODE"
; `uu` = where along the face this column is
.macro FIND_U
    lda umode
    beq :+
    bmi :++                     ; known, for a slanted one
    ldy m                       ; how far across / m, for the faces across the ray's lesser axis
    lda acc
    eor #$FF
    sta $5205
    lda invl,y
    sta $5206
    lda $5206
    ldx invh,y
    stx $5206
    clc
    adc $5205
    eor uflip
    sta uu
    jmp :++
:   lda acc
    eor #$FF
    eor uflip
    sta uu
:
.endmacro

; Rows X to rend-1 of a step's side, a lintel's, or a door's on its way up: a piece of the wall it
; is styled as, or one color.
side_rows:
    ldy new
    lda rpat,y
    and #STYLED | SATIN
    cmp #STYLED | SATIN
    beq side_satin
    and #STYLED
    bne :+
    lda #C_WALL
    ora spal
    sta exv
    jsr wall_tile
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
    lda #$FF
    sta wcol
    lda umode
    sta wmode
    jsr new_strip
    jsr wall
side_done:
    pla
    sta botend
    pla
    sta toprow
    rts
side_satin:
    lda toprow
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
    bmi @slanted
    LEAN_OF_AXIS
    ora #$30
    sta wdp+1
:   jsr satin_rows
    jmp side_done
@slanted:
    jsr satin_slant
    jmp :-

; In `rpat`: hung with satin, and for open sectors
SATIN = 2
OUTSIDE = $20
STYLED = $40
WATERY = $80
    .assert WATERY = $80, error, "heights looks for it in the carry"
SMOOTH = 8                      ; steps in scale that two columns of a slant may be apart, 12%

; The rest of the column is the wall `new`: floor and ceiling up to it, then the wall itself. All
; its lines are drawn at once, since both sides are known.
last_wall:
    ldy col
    lda s
    sta zbuf,y
    FIND_U
    ldy new
    lda rpat,y
    and #SATIN
    beq @strips
    jmp satin_wall
@strips:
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
    jsr wall_floor
    ldx cur
    lda full,x
    cmp #ROOFED
    bcc exact_ceil
    lda toprow
    cmp botend
    bcs exact_ceil
    jmp roofed_wall
exact_ceil:
    jsr wall_ceil
    lda toprow
    cmp botend
    bcs :+
    jsr wall
    jmp remember_part
:   rts

slanted_wall:
    ldx cur
    lda full,x
    bmi :++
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
    lda col
    clc
    adc #2
    cmp wcol
    bne @other
    lda octv
    cmp woct
    bne @other
    lda umode
    cmp wmode
    bne @other
    lda cur
    cmp wcur
    bne @other
    lda my
    cmp wcell
    bne @moved
@close:                         ; if hit in the same cell, all else is the same as well
    lda #0
    sta again
@same:
    lda col
    sta wcol
    lda wfull
    bpl :+
    jmp open_strip
:   lda edist
    cmp wdist
    bne @measure
    jmp exact_wall
@moved:
    lda new
    cmp wnew
    bne @other
    lda s
    sec
    sbc la
    cmp wlog
    bne @other
    ; Unless it was hit in the next cell, there could be a gap between them.
    lda my
    tax
    sbc wcell                   ; carry is set
    stx wcell
    cmp #1
    beq @close
    cmp #<-1
    beq @close
    cmp #24
    beq @close
    cmp #<-24
    beq @close
    bne @same
@other:
    ldx octn                    ; what `between` needs to know about the rays here
    lda fmins,x
    tax
    lda 0,x
    sta fmin
    lda s
    sec
    sbc la                      ; log of the wall's distance
    sta wlog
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
    jsr count_lines
    ldy new
    lda rpat,y
    and #SATIN
    beq :+
    jsr satin_lean
    stx waxis
    lda #DRAPED
    sta wfull
    bne @measure
:   jsr new_strip
    stx waxis
    ldx cur
    lda full,x
    sta wfull
    bpl @measure
    jmp open_strip
@measure:
    lda edist
    sta wdist
    ldx new
    lda rpal,x
    sta wpal
    lda #0                      ; no line of it seen yet
    sta wseen
    sta wseen+1
    lda wfull
    cmp #DRAPED
    beq :+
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
:   jmp exact_wall

; Gridlines between the first one ahead of the camera and this wall's
count_lines:
    ldy my
    ldx octn
    lda umode
    bne @minor
    lda mod24,y
    ldy majbacks,x
    beq @count
    eor #$FF
    clc
    adc #24                     ; the window starts at column 23 then
    bne @count
@minor:
    lda div24,y
    ldy majbacks+1,x
    beq @count
    eor #$FF
    clc
    adc #10                     ; it starts at row 9
@count:
    tay
    dey
    sty wlines
    rts

majbacks:                       ; does the ray go backward on its main axis, and on the other one
    .byte 0, 0, 1, 0, 0, 1, 1, 1, 0, 0, 0, 1, 1, 0, 1, 1
fmins:
    .byte fyp, 0, fyp, 0, fym, 0, fym, 0, fxp, 0, fxm, 0, fxp, 0, fxm, 0

DRAPED = $20                    ; in `wfull`: satin, which isn't in the tables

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
    lda wmode
    bmi @slanted
    LEAN_OF_AXIS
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

no_base:
    jmp exact_top

; The same, with all that known already
exact_wall:
    ldx cur
    lda lf,x
    beq no_base
    sta lh
    clc
    adc s
    LOOKUP expf
    cmp #160
    bcs no_base
    sta boty
    ldy wseen
    bmi :+
    jsr new_base
    clc
    lda boty
:   adc wfirst
    tay
    lda rowof,y
    sta blo
    lda boty
    adc wlast
    tay
    ldx rowof,y
    inx
    lda boty
    adc wplaces
    sta bplace
    cpx #ROWEND
    bcs :+
    stx botend
    jsr whole_floor
:   MEET_BOT wpal

exact_top:
    ldx cur
    lda lc,x
    beq exact_open
    sta lh
    clc
    adc s
    LOOKUP expc
    beq exact_open
    sta topy
    lda cpal,x
    sta spal
    lda wseen+1
    bmi :+
    jsr new_molding
:   lda topy
    clc
    adc wplaces+1
    sta tplace
    clc
    lda topy
    adc wlast+1
    tay
    ldx rowof,y
    inx
    stx tend
    lda topy
    adc wfirst+1
    tay
    lda rowof,y
    jsr ceil_end
exact_open:
    lda toprow
    cmp botend
    bcs :++
    lda wfull
    cmp #DRAPED
    bne :+
    jmp satin_rows
:   ldx s
    lda levelof,x
    ora wgrade
    jmp wall_parts
:   rts

; A line of this wall is on the screen for the first time: what stays the same all along it, and what to
; add to a height for its first and last row
new_base:
    lda fpal,x
    sta spal
    lda boty
    jsr rise_at
    lda edist
    adc #BASE*DISTS
    tax
    stx bset
    lda spal
    ora lowchr,x
    sta bpal
    lda firstadd,y
    sbc reachup,x               ; carry is clear, and the table has one more for that
    sta wfirst
    lda lowpage,x               ; now it is set
    adc risepage,y
    sta bline+1
    lda lastadd,y
    adc reachdown,x
    sta wlast
    lda riseat,y
    sta wplaces
    lda #$80
    sta wseen
    rts
new_molding:
    lda topy
    jsr rise_at
    lda edist
    adc #MOLDING*DISTS
    tax
    stx tset
    lda spal
    ora highchr,x
    sta tpal
    lda highpage,x
    adc risepage,y
    sta tline+1
    lda lastadd,y
    adc reachdown,x
    sta wlast+1
    lda firstadd,y
    sbc reachup,x
    sta wfirst+1
    lda riseat,y
    sta wplaces+1
    lda #$80
    sta wseen+1
    rts

; The column to the right of `col`, between two that show the same wall
between:
    inc col
    lda thbank
    sta $5115
    ldy col
    tya
    ora #32
    sta colx
    lda (p_lu),y
    sta lu
    lda (p_lv),y
    sta lv
    bit wmode
    bmi @halfway
    lda (p_m),y
    sta m
    sta $5205
    lda waxis
    bne :+
    lda (p_lx),y
    jmp :++
:   lda (p_ly),y
:   clc
    adc wlog
    sta s
    sta zbuf,y
    sta done,y
    lda #ROWEND
    sta botend
    lda #ROW0
    sta toprow
    sta exact,y
    ldx wlines
    lda wmode
    bne @minor
    ; on the main axis: fraction + m * (distance to the first gridline + lines beyond it)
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
@halfway:                       ; along a slant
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
@minor:
    ; the other one: distance / m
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
    lda wfull
    bmi :+
    jsr exact_wall
@drawn:
    dec left
    dec col
    rts
:   jsr to_strip
    jmp @drawn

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
    lda rfrom
    cmp tend
    bcs :+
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

; The open rows show the wall. Leaves carry set.
wall:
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
    lda botend                  ; too far away for pictures, so nothing for the columns beside it
    sta rend
    sta rfrom
    sta rto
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

; ---------------------------------------------------------------- walls

.segment "DRAW"

; The rest of the column is satin.
satin_wall:
    lda umode
    bmi satin_partly
    lda topy
    bne satin_partly
    lda boty
    cmp #160
    bne satin_partly
    ldx cur
    lda full,x
    cmp #ROOFED
    beq satin_partly
    jmp open_wall

; `wdp` for satin: how wide a pixel of it is, by column, at $A000
satin_lean:
    lda wmode
    bmi satin_slant
    LEAN_OF_AXIS
    ora #$30
    sta wdp+1
    rts
satin_slant:
    lda wturn
    jsr lean_page
    lda wdp+1
    ora #$30
    sta wdp+1
    rts

satin_met:
    lda wpal
    sta spal
    lda tend
    beq :+
    jsr resolve_top
:   jmp satin_open
satin_partly:
    lda umode
    sta wmode
    jsr wall_floor
    CEIL_LINE satin_met
    jsr ceil_to
    MEET_TOP wpal, MOLDING
satin_open:
    lda toprow
    cmp botend
    bcc :+
    rts
:   lda wmode
    bpl :+
    jsr satin_slant
    jmp satin_rows
:   LEAN_OF_AXIS
    ora #$30
    sta wdp+1

; Rows toprow to botend-1 show satin. One tile is enough for a whole column. Leaves carry set.
satin_rows:
    lda #$80 | B_LEANS
    sta $5115
    ldy col
    lda (wdp),y
    clc
    sbc s
    bcc :+
    lda #$FF
:   lsr
    lsr
    ldx #$80 | (B_FOLDS + 1)
    stx $5115
    ldx s
    ora $A000,x                 ; how hazy
    tay
    cpx #FOLD_HAZY
    bcs @near
    lda $A400,y
    sta jv
    lda $A500,y
    ora #$20                    ; the baker means them for $8000
    sta jv+1
    lda $A600,y
    bcc @both
@near:
    lda $A100,y
    sta jv
    lda $A200,y
    ora #$20
    sta jv+1
    lda $A300,y
@both:
    ora wpal
    sta exv
    lda #$80 | B_FOLDS
    sta $5115
    lda uu
    lsr
    and #63
    tay
    lda (jv),y
    sta wtile
    ldx toprow
    cpx #ROWMID
    bcs @lower
    lda botend
    cmp #ROWMID+1
    bcc @upper
    ldy toend-ROW0,x
    ldx col
    jsr upper_fill
    ldy botend
    lda constb_lo-ROWMID-1,y
    sta jv
    lda constb_hi-ROWMID-1,y
    sta jv+1
    lda wtile
    sec
    jmp (jv)
@lower:
    lda lower-ROW0,x
    clc
    adc botend
    ldx col
    jsr lower_fill
    sec
    rts
@upper:                         ; carry is clear
    adc upper-ROW0,x
    tay
    ldx col
    jsr upper_fill
    sec
    rts

; One tile (A) from row X to rend-1, at least one.
const_rows:
    sta wtile
    lda rend
    cpx #ROWMID
    bcs lower_rows
    cmp #ROWMID+1
    bcs both_halves
    adc upper-ROW0,x
    tay
    ldx col
upper_fill:                     ; X = column, Y = which rows
    lda constt_lo,y
    sta jv
    lda constt_hi,y
    sta jv+1
    lda wtile
    jmp (jv)
both_halves:
    ldy toend-ROW0,x
    ldx col
    jsr upper_fill
    lda rend
    ldx #ROWMID
lower_rows:
    clc
    adc lower-ROW0,x
    ldx col
lower_fill:                     ; X = column, A = which rows
    tay
    lda constb_lo,y
    sta jv
    lda constb_hi,y
    sta jv+1
    lda wtile
    jmp (jv)

.segment "CODE"
