; Walls of the usual height, seen from the usual height: whole columns of tiles from the tables.

.segment "STRIPS"
    .include "strips.inc"

; The shape for the wall whose leans are at `wdp`, at scale `s` and `uu` along its cell. X = its span and
; design; shape and tp point to its data and to the tiles of this place.
.macro FIND_STRIP
    lda #$80 | B_LEANS
    sta $5114
    ldy col
    lda (wdp),y
    .local other, same, both, beside, found
    lsr
    tax
    lda uu
    bcs other                   ; it falls the other way, so everything is mirrored
    ldy straight,x
    bpl same
    tay                         ; seen straight on, its right half is
    bmi other
same:
    ldy #0
    beq both
other:
    eor #$FF
    ldy #1
both:
    sta place
    tya
    eor wtint
    sta flip
    lda leanbank,x
    sta $5114
    lda leanpage,x
    sta slo+1
    sta shi+1
    ora #$10
    sta sbank+1
    ldx s
    ldy nearof,x
    lda (slo),y
    sta shape
    lda (shi),y
    sta shape+1
    lda (sbank),y
    sta $5115
    ; tiles of this place: beside the pictures, all along the wall is the same one
    ldy #0
    lda place
    sec
    sbc (shape),y
    iny
    cmp (shape),y
    iny
    bcs beside
    sta $5205
    lda (shape),y
    sta $5206
    ldx $5206
    bcc found
beside:
    iny
    lda (shape),y
    tax
found:
    ldy #4
    lda (shape),y
    stx $5205
    sta $5206
    lda $5205
    clc
    adc shape
    sta tp
    lda $5206
    adc shape+1
    sta tp+1
    iny
    lda (shape),y
    ora wstyle
    tax
.endmacro

; A whole one, then the floor before it and the ceiling
strip_wall:
    FIND_STRIP
strip_whole:
    lda strip_top,x
    sta rend
    lda strip_end,x
    sta lim
    lda strip_lo,x
    sta jv
    lda strip_hi,x
    sta jv+1
    ldx wstyle
    lda copybank,x
    ldx col
    jmp copy_strip
copybank:                       ; the code that copies them, for each design
    .byte $80 | 82, $80 | 85

; Is all of it in view, and clear of the lines that wait? Then the same.
strip_if_whole:
    FIND_STRIP
    ldy blo
    lda bopen
    bne :+
    ldy botend
:   tya
    cmp strip_end,x
    bcc @partly
    lda strip_top,x
    ldy topen
    bne :+
    cmp toprow
    bcc @partly
@whole:
    jmp strip_whole
@partly:
    jmp not_whole
:   cmp thi
    beq @partly
    bcs @whole
    bcc @partly

; What shows of one in rows toprow..botend-1. The tables hang from the eye, not from the floor: seen from
; another height, a wall just stands deeper or higher in them. rfrom and rto = its rows.
strip_part:
    FIND_STRIP
    lda strip_end,x
    cmp botend
    bcc :+
    lda botend
:   sta rto
    lda strip_top,x
    cmp toprow
    bcs :+
    lda toprow
:   sta rfrom
    cmp rto
    bcc :++
    lda strip_top,x             ; none: all of it is ceiling, or all is lower than the tables know
    cmp botend
    lda botend
    bcs :+
    lda toprow
:   sta rfrom
    sta rto
    rts
:   ldy strip_first,x           ; palettes and banks of this part of the cell
    lda (tp),y
    clc
    adc shape
    sta ap
    lda shape+1
    adc #0
    sta ap+1
    ; from here on, a row of the screen is a place in both
    lda ap
    adc strip_look,x            ; carry is clear
    bcc :+
    inc ap+1
:   sec
    sbc strip_top,x
    sta ap
    bcs :+
    dec ap+1
:   lda strip_first,x           ; one less: its first byte isn't a tile
    sec
    adc tp
    bcc :+
    inc tp+1
:   sec
    sbc strip_top,x
    sta tp
    bcs :+
    dec tp+1
:   sta tlow                    ; below the horizon
    lda tp+1
    sta tlow+1
    ldy rfrom
    cpy #ROWMID
    bcs :+
    lda tp
    adc strip_upper,x           ; carry is clear
    sta tp
    bcc :+
    inc tp+1
:
    lda part_lo-ROW0,y
    sta jv
    lda part_hi-ROW0,y
    sta jv+1
    ldx col
    jmp (jv)

; One row after the other, until rto. All of a tile is wall here, also of those that show more of a ceiling
; or floor.
    .repeat ROWEND - ROW0, r
.ident(.sprintf("part%d", r)):
    .if ROW0 + r = ROWMID
    lda tlow
    sta tp
    lda tlow+1
    sta tp+1
    .endif
    ldy #ROW0 + r
    cpy rto
    bcs .ident(.sprintf("out%d", r / 4))
    lda (tp),y
    sta 256*(ROW0 + r),x
    lda (ap),y
    cmp #$C0
    bcc :+
    and #$3F
    .if ROW0 + r < ROWMID
    ora wabove
    .else
    ora wbelow
    .endif
:   eor flip
    sta 256*(ROW0 + r) + 32,x
    .if r .mod 4 = 3
    .if r < 19
    jmp :+
    .endif
.ident(.sprintf("out%d", r / 4)):
    rts
:
    .endif
    .endrepeat
part_lo:
    .repeat ROWEND - ROW0, r
    .byte <.ident(.sprintf("part%d", r))
    .endrepeat
part_hi:
    .repeat ROWEND - ROW0, r
    .byte >.ident(.sprintf("part%d", r))
    .endrepeat

.segment "CODE"
copy_strip:
    sta cbank
    sta $5116
    jmp (jv)

not_whole:
    CODEBANK DRAW_BANK
    lda #STEPS_BANK
    sta $5114
    jmp partly_known

; Shows other banks, so it can't live with the rest. The wall reaches as far up as down, and the ceiling
; mirrors the floor.
strip_flats:
    lda #STEPS_BANK
    sta $5114
    lda bopen
    ora topen
    ora mixed
    bne strip_lines
    ldx lim
    cpx #ROWEND
    bcs :+
    ldy cur
    lda rpat,y
    bmi strip_lines             ; water isn't like the ceiling
    lda lf,y
    sta lh
    lda fpal,y
    sta spal
    eor cpal,y
    sta cflip
    jsr both_rows
    sec                         ; column finished
    rts
:   CODEBANK DRAW_BANK
    sec
    rts

; The same where floors or ceilings change color on the way: their lines still wait.
strip_lines:
    CODEBANK DRAW_BANK
    ldx col
    lda rend
    sta colfrom,x
    lda lim
    sta colto,x
    lda wceil
    sta colabove,x
    lda wfloor
    sta colbelow,x
    REMEMBER
    lda topy
    bne :+
    lda rend
    sta colceil,x
:
    lda toprow
    pha
    lda rend
    pha
    lda lim
    sta toprow
    ldy cur
    lda lf,y
    sta lh
    lda fpal,y
    sta spal
    jsr resolve_bot
    ldx toprow
    cpx botend
    bcs :+
    jsr floor_rows
:   pla
    sta botend
    pla
    sta toprow
    ldy cur
    lda lc,y
    sta lh
    lda cpal,y
    sta spal
    jsr resolve_top
    lda botend
    sta rend
    cmp toprow
    beq :+
    bcc :+
    jsr ceil_rows
:   sec
    rts
