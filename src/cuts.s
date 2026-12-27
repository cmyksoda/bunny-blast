; Slanted lines. A cut cell has one through it, with a different sector on either side. The ray
; code hands such cells over; here is where a ray meets the line, and how the wall there looks.
;
; Positions in a cell are counted the way the ray goes: `along` its main axis, `across` the other.

MEETS_BANK = $80 | 92
FALLING    = $A300              ; tables of the second diagonal; the first one's come before them

.segment "CUTS"
    .include "cuts.inc"         ; tables by octant or by cell number, which is CUT and up

; Y = cut cell, `near` = where the ray is across at the cell's near edge. Gives `new`, the sector
; it enters, and `into`, the one past the line, negative if they don't meet in this cell.
meet:
    sty cut
    ldx octn
    lda lies,x
    sta lie+1
    clc
    adc #8
    sta sides+1
    lda #MEETS_BANK
    sta $5115
    lda #$FF
    sta into
    tya
    eor #CUT
    tay
    lda (lie),y
    sta m+1
    cmp #>FALLING
    bcc @rising
    beq :+
    jmp @other
:   ; A diagonal down from the far corner: the ray is short of it and always gets there.
    sty here
    lda (sides),y
    sta new
    lda #0
    sec
    sbc near
    ldx near+1
    bpl :+
    sec
:   ror                         ; half the distance
    ldy #$40
    sty pull
    bne @meeting
@rising:
    ; A diagonal up from the near corner: the ray is past it, or never catches it.
    lda near+1
    bpl :+
    sty here
    lda (sides),y
    sta new
    rts
:   ldy cut
    sty here
    lda (sides),y
    sta new
    lda near
    clc
    adc m
    bcs @misses
    lda near
    ldy #$40
    sty pull
@meeting:
    ; along = distance times a factor for the two slopes
    ldy #0
    inc m+1
    sta $5205
    lda (m),y
    sta $5206
    lda $5206
    bne @misses
    lda $5205
    inc m+1
    sta along
    lda (m),y
    sta $5206
    lda $5206
    clc
    adc along
    bcs @misses
    sta along
    bit pull                    ; bit 6: the line stays in this cell all the way
    bvc @check
@meets:
    lda here
    eor #CUT
    tay
    lda (sides),y
    sta into
@misses:
    rts
@check:
    ; where is that across? Before the cell: past the line already. Beyond the cell: not there yet.
    sta $5205
    lda m
    sta $5206
    lda $5206
    clc
    adc near
    lda near+1
    adc #0
    beq @meets
    bpl @misses
    lda here
    eor #CUT
    tay
    lda (sides),y
    sta new
    rts
@other:
    ; past = how far beyond the line the ray is at the near edge
    ldy cut
    lda near
    sec
    sbc (lie),y
    sta past
    tya
    ora #$80
    tay
    lda near+1
    sbc (lie),y
    sta past+1
    asl
    lda cut
    bcc :+
    eor #CUT
:   sta here                    ; place of the sector on the ray's side
    tay
    lda (sides),y
    sta new
    ; does it get closer?
    ldy #0
    lda (m),y
    sta pull
    eor past+1
    bpl @misses
    lda past+1
    bpl :+
    lda #0
    sec
    sbc past
    sta past
    lda #0
    sbc past+1
    sta past+1
:   lda pull
    and #3
    beq @sized
    tax
    lda past+1
:   lsr
    ror past
    dex
    bne :-
    sta past+1
@sized:
    lda past+1
    bne @misses
    lda past
    jmp @meeting

; The camera's own cell is cut. Only what is ahead of the camera counts.
meet_home:
    jsr meet
    lda #0
    sta nmaj
    lda fmaj
    cmp along
    bcc :+
    lda #$FF
    sta into
:   rts

; From the ray code. Carry set: the ray meets the line without leaving its sector first, and the
; wall there is set up for `event`.
enter_cut:
    jsr meet
    lda into
    bmi @no
    ldy my
    ldx octn
    lda mod24,y
    ldy backward,x
    beq :+
    eor #$FF                    ; the window starts at column 23 then
    clc
    adc #24
:   sta nmaj
    lda new
    cmp cur
    bne @no
    jsr slant_face
    sec
    rts
@no:
    clc
    rts

; Sets up the wall where the ray meets the line, for `event`.
slant_face:
    lda into
    sta new
    lda fmaj
    sec
    sbc along
    sta sp_
    lda nmaj
    bcc :+
    sbc #1
:   cmp #13
    bcs @far
    adc #>$8000 + P_LX
    sta sp_+1
    lda #$80 | B_LOGS
    sta $5114
    ldy #0
    lda octn
    cmp #8
    lda lx
    bcc :+
    lda ly
:   clc
    adc (sp_),y
    bcs @scaled
@far:
    lda #0
@scaled:
    sta s
    ; Seen from a turned view, the line runs along an axis: use that view's tables.
    ldy cut
    lda theta
    sec
    sbc normals-CUT,y
    sta wturn
    tax
    lda turn_bank,x
    sta $5114
    lda turn_page,x
    sta sp_+1
    lda col
    sta sp_
    ldy #T_LX
    lda (sp_),y
    sta la
    ldy #T_KX
    lda (sp_),y
    sta kface
    lda #STEPS_BANK
    sta $5114
    ; place in the pattern, counted toward the right of the screen
    lda cut
    eor #CUT | 128
    tay
    lda (sides),y               ; half-lengths a cell, bit 7: this one starts with the second half
    and #$7F
    sta $5205
    lda along
    sta $5206
    lda $5206
    lsr
    lda $5205
    ror
    eor uflip
    sta uu
    lda (sides),y
    and #$80
    eor uu
    ldy here
    cpy #CUT
    bcs :+
    eor #$FF
:   sta uu
    lda #$80
    sta umode
    rts

; Y = cut cell, atx and aty = a point in it -> Y = the sector there, and `cutdir`
point_side:
    sty cut
    lda normals-CUT,y
    sta cutdir
    lda steep-CUT,y
    pha
    clc
    adc #>cut_at
    sta lie+1
    adc #8
    sta sides+1
    pla
    beq :+
    lda aty                     ; steep lines go by y
    ldx atx
    jmp @set
:   lda atx
    ldx aty
@set:
    sta along
    stx near
    ; how much the line gains or loses from the cell's edge to this point
    tya
    eor #CUT | 128
    tay
    lda (lie),y
    beq @gained                 ; 256
    sta $5205
    lda along
    sta $5206
    lda $5206
    sta along
@gained:
    tya
    ora #CUT
    tay
    lda (lie),y
    sta past+1                  ; where it starts
    lda (sides),y
    asl
    ldy cut
    lda (lie),y
    bcs @loses
    adc along
    bcc @compare
    inc past+1
    jmp @compare
@loses:
    sbc along
    bcs @compare
    dec past+1
@compare:
    sta past
    lda near
    cmp past
    lda #0
    sbc past+1
    asl
    lda cut
    bcc :+
    eor #CUT
:   tay
    lda (sides),y
    tay
    rts

; By octant * 2
lies:
    .repeat 8, i
    .byte >cut_at + i, 0
    .endrepeat
backward:
    .byte 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0
