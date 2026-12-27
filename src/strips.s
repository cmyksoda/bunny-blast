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
    .local other, same, both
    lsr
    tax
    lda uu
    bcs other                   ; it falls the other way, so everything is mirrored
    ldy straight,x
    bpl same
    tay                         ; seen straight on, its right half is
    bmi other
same:
    ldy #PALETTE_FLIP
    bne both
other:
    eor #$FF
    ldy #PALETTE_FLIP | 1
both:
    sty flip
    sta place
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
    ; tiles of this place
    ldx place
    stx $5205
    ldy #0
    lda (shape),y
    sta $5206
    ldx $5206
    iny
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

; What shows of one in rows toprow..botend-1. The tables hang from the eye, not from the floor: seen from
; another height, a wall just stands deeper or higher in them. rfrom and rto = its rows.
strip_part:
    FIND_STRIP
    ldy strip_first,x
    lda (tp),y
    iny
    sty ti
    clc
    adc shape
    sta ap
    lda shape+1
    adc #0
    sta ap+1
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
    bcs @none
    sec                         ; rows skipped at the top
    sbc strip_top,x
    pha
    clc
    adc ti
    sta ti
    pla
    clc
    adc strip_look,x
    sta li
    lda rto
    sta lim
    ldy rfrom
    cpy #ROWMID
    bcs @low
    cmp #ROWMID + 1
    bcc :+
    lda #ROWMID
    sta lim
:   lda ti
    clc
    adc strip_upper,x
    sta ti
    stx t0
    tya
    tax
    jsr @rows
    cpx rto
    bcs @done
    ldy t0
    lda ti
    sec
    sbc strip_upper,y
    sta ti
    lda rto
    sta lim
    jmp @rows
@low:
    tya
    tax
@rows:
    stx rp+1
    ldy ti
    lda (tp),y
    ldy col
    sta (rp),y
    ldy li
    lda (ap),y
    cmp #$C0                    ; more of a ceiling or floor than of the wall, but here it is all wall
    bcc :+
    and #$3F
    ora wown
:   eor flip
    ldy colx
    sta (rp),y
    inc ti
    inc li
    inx
    cpx lim
    bcc @rows
@done:
    rts
@none:
    lda toprow
    sta rfrom
    sta rto
    rts

.segment "CODE"
copy_strip:
    sta cbank
    sta $5116
    jmp (jv)

; Shows other banks, so it can't live with the rest.
strip_flats:
    CODEBANK DRAW_BANK
    lda #STEPS_BANK
    sta $5114
    lda bopen
    ora topen
    bne strip_lines
    ldx lim
    cpx #ROWEND
    bcs :+
    ldy cur
    lda lf,y
    sta lh
    lda fpal,y
    sta spal
    jsr floor_rows
:   lda rend
    cmp #ROW0
    beq :+
    ldy cur
    lda lc,y
    sta lh
    lda cpal,y
    sta spal
    jsr ceil_rows
:   sec                         ; column finished
    rts

; The same where floors or ceilings change color on the way: their lines still wait.
strip_lines:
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
