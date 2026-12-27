; Walls of the usual height, seen from the usual height: whole columns of tiles from the tables.

.segment "STRIPS"
    .include "strips.inc"

; The wall `wdp` belongs to at scale `s`, then the floor below and the ceiling above.
strip_wall:
    lda #$80 | B_LEANS
    sta $5114
    ldy col
    lda (wdp),y
    tax
    lda shapebank,x
    sta $5114
    lda shapepage,x
    sta slo+1
    sta shi+1
    sta sbank+1
    ldx s
    ldy nearof,x
    lda (slo),y
    sta ep
    lda (shi),y
    sta ep+1
    lda (sbank),y
    sta $5115
    ; palettes and banks of this part of the cell
    ldx uu
    ldy partof,x
    clc
    lda (ep),y
    adc ep
    sta ap
    lda ep+1
    adc #0
    sta ap+1
    ; tiles of this place in it
    stx $5205
    ldy #0
    lda (ep),y
    sta $5206
    ldx $5206
    iny
    lda (ep),y
    stx $5205
    sta $5206
    lda $5205
    clc
    adc ep
    sta tp
    lda $5206
    adc ep+1
    sta tp+1
    iny
    lda (ep),y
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
    ldx col
    jmp (jv)

.segment "CODE"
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
