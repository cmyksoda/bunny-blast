; BUNNY BLAST: a pink, cute, Doom-style shooter for the NES + MMC5.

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
.segment "LEVEL"
    .incbin "level.bin"
.segment "SCREENS"
    .incbin "screens.bin"
.segment "MEETS"
    .incbin "meets.bin"
.segment "SHAPES"
    .incbin "shapes.bin"
.segment "STRIPDATA"
    .incbin "strips.bin"

.segment "TABLES"
    .include "tables.s"

    .include "flats.s"
    .include "upload.s"
    .include "render.s"
    .include "strips.s"
    .include "fills.s"
    .include "cuts.s"

UPLOAD_BANK  = $80 | 86
GAME_BANK    = $80 | 87
LEVEL_BANK   = $80 | 88
SCREENS_BANK = $80 | 89
SOUND_BANK   = $80 | 90
ZONE_LINE    = TOP_ROW * 8 + 39 ; tile sets change after this line, and again every 40 lines
VIEW_TOP     = TOP_ROW * 8 - 1  ; the scrolled part begins after this one
VIEW_LINES   = 160 - HIDDEN
ZONES        = 4
VIEW_END     = 208 - HIDDEN             ; first blank line under the status bar
TICKS        = 5                ; a video frame: the four interrupts of its zones and the blank
LAST_TICK    = 12               ; the horizon of the third video frame, 12,900 cycles to go
CROWD        = 3                ; things in view that need a tick's time more
PPUCTRL_ON   = %10100000        ; NMI, 8x16 sprites
PPUCTRL_OFF  = %00100000        ; with 8x8 ones the MMC5 forgets which tile banks came last
PPUMASK_ON   = %00011110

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
    sta $5104
    lda #1
    sta $5103
    lda #$50                    ; one screen, then another one below it
    sta $5105
    stx $5113
    bit $2002
@v1:
    bit $2002
    bpl @v1
    lda #0
@clear:
    .repeat 8, i
    sta i*256,x
    .endrepeat
    inx
    bne @clear
@v2:
    bit $2002
    bpl @v2

    lda #PPUCTRL_OFF
    sta $2000

    ; the registers keep the window that was chosen when they were written
    lda #C_SPRITES / 64
    sta $5130
@spr:
    txa
    ora #(C_SPRITES .mod 64) * 4
    sta $5120,x
    inx
    cpx #8
    bne @spr
    ldx #0
    stx $5130
@bg:
    txa                         ; the lace, for lines drawn while attributes are being written
    ora #C_MISC*4
    sta $5128,x
    inx
    cpx #4
    bne @bg

    ; pointers with fixed low bytes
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
    lda #0
    sta slo
    sta sbank
    lda #DISTANCES
    sta shi

start_over:
    sei
    ldx #$FF
    txs
    lda #GAME_BANK
    sta cbank
    sta $5116
    lda frozen
    bne :+
    jsr title_loop
:   jsr screen_off
    jsr new_game
    lda #$28                    ; the hem of the cloth, past the last row
    sta $2006
    lda #0
    sta $2006
    lda #HEM
    ldx #32
:   sta $2007
    dex
    bne :-
    ldx #2
    stx shift
    jsr set_lines
    lda #VIEW_END
    sta lines+4
    lda #VIEW_TOP
    sta $5203
    lda #0
    sta irqstep
    sta topwin
    sta counting
    bit $2002
:   bit $2002
    bpl :-
    lda #$80
    sta $5204
    lda #0
    sta $2005
    sta $2005
    lda #PPUCTRL_ON
    sta $2000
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
    lda #GAME_BANK
    sta cbank
    sta $5116
wait_turn:                      ; until then, this bank's sprites are still on screen
    lda ready
    bne wait_turn
    jsr draw_sprites
    jsr status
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

.macro PAUSE turns              ; 5 cycles each, and one more
    ldx #turns
:   dex
    bne :-
.endmacro

nmi:
    pha
    txa
    pha
    tya
    pha
    lda topwin
    sta $5130
    bit $2002
    lda #0                      ; back to the top of the lace
    sta $2005
    sta $2005
    sta irqstep
    lda #VIEW_TOP
    sta $5203
    inc vcount
    inc ticks
    lda counting
    beq :+
    lda #0
    sta counting
    jsr set_lines
    lda #VIEW_END
    sta lines+4
:   lda $2002
    and #$20
    beq @calm
    ; Too many sprites on some line, so start the list elsewhere: parts flicker, none vanish.
    ldx upshown
    stx $5113
    lda vcount
    sec
    sbc lastup
    lsr
    lda #WAND_SPRITES*4
    bcs :+
    lda oamend,x
    lsr
    adc #WAND_SPRITES*2
    and #$FC
:   eor #$FF
    sec
    adc #0
    sta $2003
    lda #>OAM
    sta $4014
    lda wb
    sta $5113
@calm:
    jsr play_sound
    pla
    tay
    pla
    tax
    pla
nmi_end:
    rti

play_sound:
    lda #SOUND_BANK
    sta $5116
    jsr sound_tick
    lda cbank
    sta $5116
    rts

; Two splits scroll the view alone: the head bob. Between them its zones change tile sets.
irq:
    pha
    lda $5204
    lda irqstep
    beq irq_top
    cmp #ZONES
    bcs irq_below
    txa
    pha
    ldx irqstep
    inc irqstep
    inc ticks
    lda lines,x
    sta $5203
    txa
    ldx #8                      ; reach the end of the scanline
@delay:
    dex
    bne @delay
    sta $5130
    pla
    tax
    pla
split_end:
    rti

.macro SCROLL_TO line, wait
    lda #0
    sta $2006
    lda line
    sta $2005
    lda #0
    sta $2005
    ldx #wait
:   dex
    bne :-
.endmacro

irq_top:
    txa
    pha
    SCROLL_TO shown, 8
    lda #<((TOP_ROW * 32))
    sta $2006
    inc irqstep
    lda lines
    sta $5203
    pla
    tax
    pla
top_end:
    rti

irq_below:
    bne irq_view_end
    txa
    pha
    SCROLL_TO #(TOP_ROW + 20) * 8, 7
    lda #<((TOP_ROW + 20) * 32)
    sta $2006
    inc irqstep
    lda lines+4
    sta $5203
    pla
    tax
    pla
below_end:
    rti

; Lines of the interrupts for this much of a scroll
set_lines:
    lda #TOP_ROW * 8
    clc
    adc shift
    sta shown
    ldx #2
:   lda zone_lines,x
    sec
    sbc shift
    sta lines,x
    dex
    bpl :-
    lda #VIEW_TOP + VIEW_LINES
    sta lines+3
    rts
zone_lines:
    .byte ZONE_LINE, ZONE_LINE + 40, ZONE_LINE + 80

; By ticks: with fewer columns than this left there is time for a whole one. The picture goes up at
; the end of the third video frame, 8,400 cycles after tick 13.
hurry:
    .res 9, 255
    .byte 15, 10, 4, 0, 0, 255
; With fewer than this at first, all of them can be whole.
roomy:
    .res 9, 255
    .byte 9, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0
; With fewer than this, time for a wall of its own at least
rush:
    .res 10, 255
    .byte 12, 6, 0, 0, 255

irq_wait:
    inc ticks
    pla
wait_end:
    rti

; The new picture goes up while the screen is blanked below the status bar, then its
; attributes stay ahead of the beam.
irq_view_end:
    lda ready
    beq irq_wait
    lda vcount                  ; three video frames per picture, never fewer
    sec
    sbc lastup
    cmp #2
    bcc irq_wait
    txa
    pha
    tya
    pha
    ; By now the beam is in the middle of the line. Switching off near a line's ends would
    ; scramble sprite memory once the picture returns.
irq_upload:
    lda #0
    sta $2001
    lda #PPUCTRL_OFF            ; no NMI in the middle of this
    sta $2000
    bit $2002
    lda #>UPLOAD_FIRST
    sta $2006
    lda #<UPLOAD_FIRST
    sta $2006
    lda #2
    sta $5104
    lda #UPLOAD_BANK
    sta $5116
    lda upbank
    sta upshown
    sta $5113
    jsr upload_nt
    lda hudgo
    beq :+
    jsr upload_hud
    jmp @up
:   PAUSE 45                    ; as long as that takes: the split below counts on it
@up:
    lda bobbed
    sta shift
    jsr set_lines
    lda #0
    sta $2003
    lda #>OAM
    sta $4014
    lda $5204
    and #$40                    ; still in a picture, with the screen off?
    sta counting
    bit counting                ; the split below counts on these cycles as well
    nop
    lda #0
    sta $5130
    sta $2005
    sta $2005
    lda #1                      ; `upload_ex` makes the first split itself
    sta irqstep
    lda lines
    sta $5203
    lda #PPUMASK_ON
picture_on:
    sta $2001
    jsr upload_ex
    inc vcount
    lda vcount
    sta lastup
    lda #0
    sta ticks
    ; The MMC5 starts over when the screen comes back, but FCEUmm's goes on from where it stopped.
    lda counting
    beq @fresh
    ldx #4
@later:
    lda lines,x
    clc
    adc #VIEW_END+1
    sta lines,x
    dex
    bpl @later
    lda lines
    sta $5203
@fresh:
    bit $2002
    lda #PPUCTRL_ON
    sta $2000
    lda #0
    sta ready
    lda wb
    sta $5113
    jsr play_sound
    pla
    tay
    pla
    tax
    pla
upload_end:
    rti

; Status bar tiles: three rows of digits, four rows of face.
.segment "UPLOAD"
.macro HUD_RUN row, column, from, count
    lda #>($2000 + (row)*32 + (column))
    sta $2006
    lda #<($2000 + (row)*32 + (column))
    sta $2006
    .repeat count, i
    lda from + i
    sta $2007
    .endrepeat
.endmacro


; There is time for one part a picture: the hearts, then the stars, then the face. Each takes two
; whole lines with its pause, so what comes after still happens between lines.
upload_hud:
    dec hudgo
    bne :+
    jmp hud_face
:   lda hudgo
    lsr
    bcc hud_hearts
    HUD_RUN 23, 24, hudtop+4, 4
    HUD_RUN 24, 24, hudmid+4, 4
    HUD_RUN 25, 24, hudlow+4, 4
    PAUSE 13
    rts
hud_hearts:
    HUD_RUN 23, 5, hudtop, 4
    HUD_RUN 24, 5, hudmid, 4
    HUD_RUN 25, 5, hudlow, 4
    PAUSE 13
    rts
hud_face:
    .repeat 4, r
    HUD_RUN 22+r, 14, hudface+r*4, 4
    .endrepeat
    PAUSE 6
    rts

.segment "VECTORS"
    .word nmi, reset, irq

    .include "sound.s"
    .include "game.s"
