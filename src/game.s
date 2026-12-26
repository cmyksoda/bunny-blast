; Level loading, movement, and everything that isn't drawing.

.segment "GAME"

LEVEL_COLS = level + 1152

load_level:
    lda #0
    jsr copy_bank
    lda #1
    jsr copy_bank
    ldx #0
@cols:
    lda LEVEL_COLS,x
    sta fh,x
    lda LEVEL_COLS+128,x
    sta fh+128,x
    lda LEVEL_COLS+256,x
    sta fh+256,x
    lda LEVEL_COLS+384,x
    sta fh+384,x
    inx
    bpl @cols
    lda LEVEL_COLS+512
    sta nsec
    lda #0
    sta wb
    sta $5113
    ldx #4
@start:
    lda LEVEL_COLS+513,x
    sta px,x                    ; px, py and theta are laid out like the level's start
    dex
    bpl @start
    rts

; Maps and ray code go into both WRAM banks, since either may be on show while drawing.
copy_bank:
    sta $5113
    ldx #0
@map:
    lda level,x
    sta MAPN,x
    lda level+256,x
    sta MAPN+256,x
    lda level+512,x
    sta MAPN+512,x
    lda level+768,x
    sta MAPN+768,x
    inx
    bne @map
@tail:
    lda level+1024,x
    sta MAPN+1024,x
    inx
    bpl @tail
    ldx #0
@code:
    lda __RAYCODE_LOAD__,x
    sta __RAYCODE_RUN__,x
    lda __RAYCODE_LOAD__+256,x
    sta __RAYCODE_RUN__+256,x
    lda __RAYCODE_LOAD__+512,x
    sta __RAYCODE_RUN__+512,x
    lda __RAYCODE_LOAD__+768,x
    sta __RAYCODE_RUN__+768,x
    lda __RAYCODE_LOAD__+1024,x
    sta __RAYCODE_RUN__+1024,x
    lda __RAYCODE_LOAD__+1280,x
    sta __RAYCODE_RUN__+1280,x
    inx
    bne @code
    rts

.import __RAYCODE_LOAD__, __RAYCODE_RUN__, __RAYCODE_SIZE__
.assert __RAYCODE_SIZE__ <= 1536, lderror, "ray code outgrew its copy loop"

game_tick:
    ldx #6                      ; stand-in for the game: about 7,700 cycles
    ldy #0
@burn:
    dey
    bne @burn
    dex
    bne @burn
    rts

level:
    .incbin "level.bin"
