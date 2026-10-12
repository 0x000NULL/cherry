; hello.sms: Cherry's app golden (MIT). Sets up the VDP, writes "HELLO CHERRY" on the paper
; background and the Cherry sprite (two 8x16 sprites, zoomed to 32x32) above it, then waits in
; MainLoop (fixed at $0070) on HALT, counting frame interrupts at FrameCount.
;
; Build: scripts/build-test-roms.ps1 (or .sh), WLA-DX at scripts/wla-dx-pin.txt.
; cherry-test/tests/own_roms.rs checks it reaches MainLoop with interrupts running.

.memorymap
  defaultslot 0
  slotsize $8000
  slot 0 $0000
.endme

.rombankmap
  bankstotal 1
  banksize $8000
  banks 1
.endro

.smstag

.define VDPControl $bf
.define VDPData    $be
.define FrameCount $c010     ; 16-bit, incremented by the frame interrupt
.define NameTable  $3800
.define SpriteTable $3f00

.bank 0 slot 0
.orga $0000
  di
  im 1
  ld sp, $dff0
  jp Init

.orga $0038
FrameIrq:
  push af
  push hl
  in a, (VDPControl)        ; acknowledge
  ld hl, (FrameCount)
  inc hl
  ld (FrameCount), hl
  pop hl
  pop af
  ei
  reti

.orga $0066
  retn

.orga $0070
MainLoop:
  halt
  jr MainLoop

.orga $0080
; Sets the VDP address to HL (with the code in bits 14-15).
SetAddr:
  ld a, l
  out (VDPControl), a
  ld a, h
  out (VDPControl), a
  ret

Init:
  ; Registers 0-10.
  ld hl, VdpRegs
  ld b, VdpRegsEnd - VdpRegs
  ld c, $80
-:
  ld a, (hl)
  out (VDPControl), a
  ld a, c
  out (VDPControl), a
  inc hl
  inc c
  djnz -

  ; Clear the VRAM.
  ld hl, $4000
  call SetAddr
  ld bc, $4000
-:
  xor a
  out (VDPData), a
  dec bc
  ld a, b
  or c
  jr nz, -

  ; Both palettes.
  ld hl, $c000
  call SetAddr
  ld hl, Palette
  ld b, 32
  ld c, VDPData
  otir

  ; The font at tile 1, the Cherry at tile 16.
  ld hl, $4000 | (1 * 32)
  call SetAddr
  ld hl, FontTiles
  ld b, FontTilesEnd - FontTiles
  ld c, VDPData
  otir
  ld hl, $4000 | (16 * 32)
  call SetAddr
  ld hl, CherryTiles
  ld b, CherryTilesEnd - CherryTiles
  otir

  ; "HELLO CHERRY" on row 15, from column 10.
  ld hl, $4000 | (NameTable + (15 * 32 + 10) * 2)
  call SetAddr
  ld hl, Message
-:
  ld a, (hl)
  cp $ff
  jr z, +
  out (VDPData), a
  xor a
  out (VDPData), a
  inc hl
  jr -
+:

  ; The sprites: two 8x16 sprites (tiles 16/17 and 18/19), zoomed: 32x32 at (112, 56).
  ld hl, $4000 | SpriteTable
  call SetAddr
  ld a, 55                    ; Y is one less than the line
  out (VDPData), a
  out (VDPData), a
  ld a, $d0                   ; end of the list
  out (VDPData), a
  ld hl, $4000 | (SpriteTable + $80)
  call SetAddr
  ld a, 112
  out (VDPData), a
  ld a, 16
  out (VDPData), a
  ld a, 128
  out (VDPData), a
  ld a, 18
  out (VDPData), a

  ld hl, 0
  ld (FrameCount), hl
  ; Display on, frame interrupt on, 8x16 zoomed sprites.
  ld a, $e3
  out (VDPControl), a
  ld a, $81
  out (VDPControl), a
  ei
  jp MainLoop

VdpRegs:
  .db $06, $a3, $ff, $ff, $ff, $ff, $fb, $00, $00, $00, $ff
VdpRegsEnd:

; Font tile numbers: H=1 E=2 L=3 O=4 C=5 R=6 Y=7, space = 0.
Message:
  .db 1, 2, 3, 3, 4, 0, 5, 1, 2, 6, 6, 7, $ff

.include "assets.inc"
