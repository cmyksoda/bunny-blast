; Walls of the usual height, seen from the usual height: whole columns of tiles from the tables.

.segment "STRIPS"
    .include "strips.inc"

; The wall whose leans are at `wdp`, at scale `s`, then the floor before it and the ceiling.
strip_wall:
    lda #$80 | B_LEANS
    sta $5114
    ldy col
    lda (wdp),y
    lsr
    tax
    lda uu
    bcs @other                  ; it falls the other way, so everything is mirrored
    ldy straight,x
    bpl @same
    tay                         ; seen straight on, its right half is
    bmi @other
@same:
    ldy #PALETTE_FLIP
    bne :+
@other:
    eor #$FF
    ldy #PALETTE_FLIP | 1
:   sty flip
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
    ; palettes and banks of this part of the cell
    ldx place
    ldy partof,x
    clc
    lda (shape),y
    adc shape
    sta ap
    lda shape+1
    adc #0
    sta ap+1
    ; tiles of this place in it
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
