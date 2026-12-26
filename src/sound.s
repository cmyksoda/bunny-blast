; Music and sound effects, stepped once a video frame. The game asks for sounds by leaving
; their numbers in songreq and sfxreq.

.bss
songreq:  .res 1
sfxreq:   .res 1
sorder:   .res 1                ; place in the song's pattern list
srow:     .res 1
swait:    .res 1
sage:     .res 3                ; video frames since each note began
snote:    .res 3
slasthi:  .res 2                ; writing an unchanged high byte would click
sdrum:    .res 1
sdrumt:   .res 1

.zeropage
songp:    .res 2
patp:     .res 2
fxp_:     .res 2

.segment "SOUND"
    .include "music.s"

sound_tick:
    ldx songreq
    beq @nosong
    lda #0
    sta songreq
    dex
    txa
    asl
    tax
    lda songs,x
    sta songp
    lda songs+1,x
    sta songp+1
    lda #$0F
    sta $4015
    lda #$08
    sta $4001
    sta $4005
    lda #0
    sta sorder
    sta sdrum
    sta fxp_+1
    ldx #2
@reset:
    sta snote,x
    dex
    bpl @reset
    lda #$FF
    sta slasthi
    sta slasthi+1
    lda #63
    sta srow
    lda #1
    sta swait
@nosong:
    lda songp+1
    bne :+
    rts
:   ldx sfxreq
    beq @nosfx
    lda #0
    sta sfxreq
    dex
    txa
    asl
    tax
    lda effects,x
    sta fxp_
    lda effects+1,x
    sta fxp_+1
@nosfx:
    ldx #2
@older:
    lda sage,x
    cmp #63
    bcs :+
    inc sage,x
:   dex
    bpl @older

    dec swait
    bne @play
    ldy #0
    lda (songp),y
    sta swait
    ldy srow
    iny
    tya
    and #63
    sta srow
    bne @row
    ; next pattern
@next:
    inc sorder
    ldy sorder
    lda (songp),y
    cmp #255
    bne :+
    lda #0
    sta sorder
    beq @next
:   clc
    adc #>patterns
    sta patp+1
    lda #<patterns
    sta patp
@row:
    ldx #0
    lda srow
@channel:
    tay
    pha
    lda (patp),y
    beq @hold
    cmp #255
    bne :+
    lda #0
:   sta snote,x
    lda #0
    sta sage,x
@hold:
    pla
    clc
    adc #64
    inx
    cpx #3
    bne @channel
    tay
    lda (patp),y
    beq @play
    cmp #255
    beq @play
    sta sdrum
    lda #0
    sta sdrumt

@play:
    ; lead: a bell, with a little shake once it has rung a while
    ldx snote
    beq @leadoff
    ldy sage
    lda bell,y
    ora #$B0
    sta $4000
    lda sage
    and #7
    tay
    lda sage
    cmp #14
    bcs :+
    ldy #0
:   lda note_lo,x
    clc
    adc shake,y
    sta $4002
    lda note_hi,x
    cmp slasthi
    bne @newhi
    ldy sage
    bne @second
@newhi:
    sta slasthi
    sta $4003
    jmp @second
@leadoff:
    lda #$B0
    sta $4000

@second:
    lda fxp_+1
    beq :+
    jmp @effect
:   ldx snote+1
    beq @secondoff
    ldy sage+1
    lda pluck,y
    ora #$70
    sta $4004
    lda note_lo,x
    sta $4006
    lda note_hi,x
    cmp slasthi+1
    bne :+
    ldy sage+1
    bne @drums
:   sta slasthi+1
    sta $4007
    jmp @drums
@secondoff:
    lda #$70
    sta $4004

@drums:
    ldx sdrum
    beq @nodrum
    lda sdrumt
    cmp #12
    bcs @nodrum
    inc sdrumt
    adc drum_at-1,x             ; carry is clear
    tay
    lda drum_vol,y
    ora #$30
    sta $400C
    lda drum_pitch-1,x
    sta $400E
    lda #$08
    sta $400F
    jmp @bass
@nodrum:
    lda #$30
    sta $400C

@bass:
    ldx snote+2
    beq @bassoff
    lda sage+2
    cmp #14
    bcs @bassoff
    lda #$FF
    sta $4008
    lda note_lo,x               ; an octave down, where the triangle is round
    asl
    sta t_lo
    lda note_hi,x
    rol
    pha
    lda t_lo
    sta $400A
    pla
    sta $400B
    rts
@bassoff:
    lda #$80
    sta $4008
    sta $400B
    rts

; An effect borrows the second pulse and the noise.
@effect:
    ldy #0
    lda (fxp_),y
    bne :+
    sta fxp_+1
    lda #$FF
    sta slasthi+1
    jmp @drums
:   sta $4004
    iny
    lda (fxp_),y
    sta $4006
    iny
    lda (fxp_),y
    cmp slasthi+1
    beq :+
    sta slasthi+1
    sta $4007
:   iny
    lda (fxp_),y
    pha
    lsr
    lsr
    lsr
    lsr
    ora #$30
    sta $400C
    pla
    and #15
    sta $400E
    lda #$08
    sta $400F
    lda fxp_
    clc
    adc #4
    sta fxp_
    bcc @bass
    inc fxp_+1
    jmp @bass

bell:
    .byte 11,10,9,8,8,7,7,6,6,6,5,5,5,5,4,4,4,4,4,3,3,3,3,3,3,3,2,2,2,2,2,2
    .byte 2,2,2,2,2,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,0,0,0,0,0,0,0,0
pluck:
    .byte 7,7,6,5,4,3,2,2,1,1,1,1,1,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0
    .byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0
shake:
    .byte 0,1,1,0,0,<-1,<-1,0
drum_at:
    .byte 0, 12, 24
drum_pitch:
    .byte $0E, $07, $01
drum_vol:
    .byte 9,8,6,4,3,2,1,0,0,0,0,0
    .byte 8,7,6,5,4,3,3,2,2,1,1,0
    .byte 4,2,1,0,0,0,0,0,0,0,0,0
.bss
t_lo:     .res 1
