; longshot: a pink, cute, Doom-style engine for the NES + MMC5.

.include "bake.inc"
.include "zp.s"

.segment "HEADER"
    .byte "NES", $1A
    .byte 64                    ; 1 MB PRG
    .byte 128                   ; 1 MB CHR
    .byte $50, $08              ; mapper 5, NES 2.0
    .byte 0, 0
    .byte $09                   ; 32 KB PRG-RAM
    .byte 0, 0, 0, 0, 0

.segment "DATA"
    .incbin "data.bin"

.segment "CHR"
    .incbin "chr.bin"

.segment "TABLES"
    .include "tables.s"

    .include "fills.s"
    .include "upload.s"
    .include "render.s"

UPLOAD_BANK = $80 | 86
GAME_BANK   = $80 | 87
SPLIT_LINE  = 94                ; horizon: tile sets change on the next line
VIEW_END    = 207
LATE        = 5                 ; ticks: just past the horizon of the third video frame
PPUCTRL_ON  = %10100000         ; NMI, 8x16 sprites
PPUMASK_ON  = %00011110

.segment "CODE"

reset:
    sei
    cld
    ldx #$FF
    txs
    inx
    stx $2000
    stx $2001
    stx $4010
    stx $5204
    lda #$40
    sta $4017
    lda #3
    sta $5100                   ; four 8 KB windows
    sta $5101                   ; 1 KB CHR banks
    lda #2
    sta $5102
    lda #1
    sta $5103
    lda #2
    sta $5104
    lda #0
    sta $5105                   ; one screen
    sta $5130
    sta $5113
    bit $2002
@v1:
    bit $2002
    bpl @v1
    lda #0
    tax
@clear:
    sta $00,x
    sta $0100,x
    sta $0200,x
    sta $0300,x
    sta $0400,x
    sta $0500,x
    sta $0600,x
    sta $0700,x
    sta $5C00,x
    sta $5D00,x
    sta $5E00,x
    sta $5F00,x
    inx
    bne @clear
@v2:
    bit $2002
    bpl @v2

    lda #$20
    sta $2006
    lda #0
    sta $2006
    ldy #8
    ldx #0
@nt:
    sta $2007
    inx
    bne @nt
    dey
    bne @nt
    lda #$3F
    sta $2006
    stx $2006
@pal:
    lda bgpal,x
    sta $2007
    inx
    cpx #16
    bne @pal
    ldx #0
@bg:
    txa
    sta $5128,x
    inx
    cpx #4
    bne @bg

    lda #GAME_BANK
    sta cbank
    sta $5116
    jsr load_level

    ; pointers with fixed low bytes
    lda #80
    sta kp1
    lda #160
    sta kp2
    ldx #PATTERN_ROWS-1
    ldy #PATTERN_ROWS*2-2
@rows:
    lda rowlog,x
    sta ur,y
    sta vr,y
    dey
    dey
    dex
    bpl @rows
    ldx #0
    txa
@thp:
    sta p_oct,x
    clc
    adc #32
    inx
    inx
    cpx #16
    bne @thp

    lda #LATE
    sta late
    lda #1
    sta $5104
    lda #SPLIT_LINE
    sta $5203
    lda #$80
    sta $5204
    bit $2002
    lda #PPUCTRL_ON
    sta $2000
    lda #0
    sta $2005
    sta $2005
    lda #PPUMASK_ON
    sta $2001
    cli

frame_loop:
    lda #GAME_BANK
    sta cbank
    sta $5116
    jsr game_tick
frame_begin:
    jsr render_frame
frame_done:
@wait:
    lda ready
    bne @wait
    lda wb
    sta upbank
    eor #1
    sta wb
    sta $5113
    inc ready
    inc frames
    bne frame_loop
    inc frames+1
    jmp frame_loop

; ---------------------------------------------------------------- interrupts

nmi:
    pha
    lda #0
    sta $5130
    sta irqstep
    lda #SPLIT_LINE
    sta $5203
    inc vcount
    inc ticks
    pla
nmi_end:
    rti

irq:
    pha
    lda $5204
    lda irqstep
    bne irq_upload
    txa
    pha
    ldx #13                     ; reach the end of the scanline
@delay:
    dex
    bne @delay
    lda #1
    sta $5130
    inc ticks
    lda #VIEW_END
    sta $5203
    inc irqstep
    pla
    tax
    pla
split_end:
    rti

irq_wait:
    pla
wait_end:
    rti

; The new picture goes up while the screen is blanked below the view, then its attributes
; stay ahead of the beam.
irq_upload:
    lda ready
    beq irq_wait
    lda vcount                  ; three video frames per picture, never fewer
    sec
    sbc lastup
    cmp #2
    bcc irq_wait
    txa
    pha
    ldx #12
@edge:
    dex
    bne @edge
    lda #0
    sta $2001
    sta $2000
    lda #2
    sta $5104
    lda #UPLOAD_BANK
    sta $5116
    lda upbank
    sta $5113
    bit $2002
    lda #$20
    sta $2006
    lda #$40
    sta $2006
    jsr upload_nt
    lda #0
    sta $2003
    lda #2
    sta $4014
    inc vcount
    lda vcount
    sta lastup
    lda #0
    sta irqstep
    sta ticks
    sta $5130
    sta $2005
    sta $2005
    lda #SPLIT_LINE
    sta $5203
    lda #PPUMASK_ON
    sta $2001
    jsr upload_ex
    bit $2002
    lda #PPUCTRL_ON
    sta $2000
    lda #0
    sta ready
    lda wb
    sta $5113
    lda cbank
    sta $5116
    pla
    tax
    pla
upload_end:
    rti

.segment "VECTORS"
    .word nmi, reset, irq

    .include "game.s"
