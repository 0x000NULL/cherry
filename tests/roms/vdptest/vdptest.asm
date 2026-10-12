; vdptest.sms: Cherry's own self-checking VDP tests (MIT). Each test stores its result at
; Results + n (0 not run, 1 pass, 2 fail); when all have run, Done holds $A5 and the report screen
; is up: the test names with PASS / FAIL, drawn with the scroll locks on (below).
;
;   0 V COUNTER     one frame of V counter steps by polling: each step +1, except DAh -> D5h
;                   (NTSC, 192 lines), and 262 steps bring it back to where it started
;   1 FRAME IRQ     the frame interrupt, two frames running: the handler reads V count C1h twice
;   2 LINE IRQ      register 10 = 31: the handler reads V counts 1Fh 3Fh 5Fh 7Fh 9Fh BFh, and no
;                   more, in one frame (the counter underflows on lines 31 + 32k of 0-192)
;   3 OVERFLOW 9    nine sprites on one line set the overflow flag within a frame
;   4 NO OVERFLOW 8 eight do not
;   5 COLLISION     two overlapping opaque sprites set the collision flag
;   6 NO COLLISION  eight side by side do not
;
; The report screen: horizontal scroll 8 with the top two rows locked (register 0 bit 6), vertical
; scroll 8 with the right eight columns locked (bit 7), the left column blanked (bit 5). The title
; (name row 1) shows unshifted at the top; everything below moves right a column and up a row.
; Two digit rulers (the name row number mod 10) sit side by side: name column 22 scrolls with the
; text (screen column 23), name column 25 is in the locked columns (screen column 26), so the right
; ruler reads one row behind the left.
;
; Build: scripts/build-test-roms.ps1 (or .sh). Font: scripts/make-vdptest-assets.py.
; cherry-test/tests/own_roms.rs checks the results; tests/golden.toml pins the report screen.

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

.define VDPControl  $bf
.define VDPData     $be
.define VCounter    $7e
.define Results     $c100   ; 7 bytes
.define Done        $c110   ; $A5 when every test has run
.define LogPtr      $c112   ; the next free byte of Log
.define VStart      $c114
.define Log         $c120   ; V counts read by the interrupt handler
.define LogEnd      $c140
.define NameTable   $3800
.define SpriteTable $3f00
.define SolidTile   100     ; colour 1 everywhere, at VRAM $0C80
.define Tests       7

.bank 0 slot 0
.orga $0000
  di
  im 1
  ld sp, $dff0
  jp Init

; Logs the V count (read first) and acknowledges. The log stops at LogEnd.
.orga $0038
Irq:
  push af
  in a, (VCounter)
  push hl
  ld hl, (LogPtr)
  ld (hl), a
  ld a, l
  cp LogEnd & $ff
  jr z, +
  inc hl
  ld (LogPtr), hl
+:
  in a, (VDPControl)
  pop hl
  pop af
  ei
  reti

.orga $0066
  retn

.orga $0080
; Sets the VDP address to HL (with the code in bits 14-15).
SetAddr:
  ld a, l
  out (VDPControl), a
  ld a, h
  out (VDPControl), a
  ret

; Register B = A.
SetReg:
  out (VDPControl), a
  ld a, b
  or $80
  out (VDPControl), a
  ret

; Polls the status (interrupts off) until the frame flag; D = every status read ORed together.
WaitFrame:
  ld d, 0
-:
  in a, (VDPControl)
  or d
  ld d, a
  and $80
  jr z, -
  ret

ClearLog:
  ld hl, Log
  ld (LogPtr), hl
  ret

; Z when the log holds exactly the B bytes at HL.
CheckLog:
  ld de, Log
  ld a, (LogPtr)
  sub e
  cp b
  ret nz
-:
  ld a, (de)
  cp (hl)
  ret nz
  inc hl
  inc de
  djnz -
  ret

; A = 1 on Z (pass), 2 otherwise.
Verdict:
  ld a, 1
  ret z
  inc a
  ret

DisplayOff:
  ld a, $80
  ld b, 1
  jp SetReg

DisplayOn:
  ld a, $c0
  ld b, 1
  jp SetReg

; Writes the sprite table from HL (n, n Ys, n Xs; every sprite the solid tile) with the display
; off, then turns the display on.
SetSprites:
  push hl
  call DisplayOff
  ld hl, $4000 | SpriteTable
  call SetAddr
  pop hl
  ld b, (hl)
  inc hl
  push bc
-:
  ld a, (hl)
  out (VDPData), a
  inc hl
  djnz -
  ld a, $d0
  out (VDPData), a
  push hl
  ld hl, $4000 | (SpriteTable + $80)
  call SetAddr
  pop hl
  pop bc
-:
  ld a, (hl)
  out (VDPData), a
  ld a, SolidTile
  out (VDPData), a
  inc hl
  djnz -
  jp DisplayOn

; Prints the zero-terminated string at DE at VRAM address HL (a name-table entry, code bits set).
Print:
  call SetAddr
-:
  ld a, (de)
  or a
  ret z
  sub $20
  out (VDPData), a
  xor a
  out (VDPData), a
  inc de
  jr -

; Draws the digits 0-9 repeating down the 28 name rows from HL (row 0's entry, code bits set).
Ruler:
  ld b, 28
  ld e, 0
-:
  call SetAddr
  ld a, e
  add a, $10           ; '0' - $20
  out (VDPData), a
  xor a
  out (VDPData), a
  ld a, e
  inc a
  cp 10
  jr nz, +
  xor a
+:
  ld e, a
  push bc
  ld bc, 64
  add hl, bc
  pop bc
  djnz -
  ret

Init:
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

  ; Clear the VRAM (the display is off).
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

  ld hl, $c000
  call SetAddr
  ld hl, Palette
  ld b, 32
  ld c, VDPData
  otir

  ld hl, $4000
  call SetAddr
  ld hl, FontTiles
  ld bc, FontTilesEnd - FontTiles
-:
  ld a, (hl)
  out (VDPData), a
  inc hl
  dec bc
  ld a, b
  or c
  jr nz, -

  ld hl, $4000 | (SolidTile * 32)
  call SetAddr
  ld b, 8
-:
  ld a, $ff
  out (VDPData), a
  xor a
  out (VDPData), a
  out (VDPData), a
  out (VDPData), a
  djnz -

  ld hl, NoSprites
  call SetSprites

  ld hl, Results
  ld b, LogEnd - Results
  xor a
-:
  ld (hl), a
  inc hl
  djnz -
  call ClearLog

; 0: V counter steps over one frame.
TestVCounter:
  call WaitFrame
  ld c, VCounter
  in b, (c)
  ld a, b
  ld (VStart), a
  ld de, 262
  ld h, 0
VcLoop:
  in a, (c)
  cp b
  jr z, VcLoop
  ld l, a
  ld a, b
  inc a
  cp l
  jr z, VcStep
  ld a, b
  cp $da
  jr nz, VcBad
  ld a, l
  cp $d5
  jr z, VcStep
VcBad:
  inc h
VcStep:
  ld b, l
  dec de
  ld a, d
  or e
  jr nz, VcLoop
  ld a, (VStart)
  cp b
  jr nz, +
  ld a, h
  or a
+:
  call Verdict
  ld (Results + 0), a

; 1: the frame interrupt, two frames.
TestFrameIrq:
  call ClearLog
  call WaitFrame
  ld a, $e0
  ld b, 1
  call SetReg
  ei
  halt
  halt
  di
  call DisplayOn
  ld hl, FrameIrqWant
  ld b, 2
  call CheckLog
  call Verdict
  ld (Results + 1), a

; 2: the line interrupt every 32 lines.
TestLineIrq:
  call ClearLog
  ld a, 31
  ld b, 10
  call SetReg
  call WaitFrame
  ld a, $16
  ld b, 0
  call SetReg
  ei
-:
  in a, (VCounter)
  or a
  jr nz, -
-:
  in a, (VCounter)
  cp $c8
  jr nz, -
  di
  ld a, $06
  ld b, 0
  call SetReg
  ld a, $ff
  ld b, 10
  call SetReg
  ld hl, LineIrqWant
  ld b, 6
  call CheckLog
  call Verdict
  ld (Results + 2), a

; 3-6: sprite overflow and collision, each over one whole frame.
TestSprites:
  ld hl, NineSprites
  call SpriteFrame
  ld a, d
  and $40
  cp $40
  call Verdict
  ld (Results + 3), a

  ld hl, EightSprites
  call SpriteFrame
  push de
  ld a, d
  and $40
  call Verdict
  ld (Results + 4), a
  pop de
  ld a, d
  and $20
  call Verdict
  ld (Results + 6), a

  ld hl, TwoSprites
  call SpriteFrame
  ld a, d
  and $20
  cp $20
  call Verdict
  ld (Results + 5), a
  jp Report

; Shows the sprites at HL, then returns D = the status flags of one whole frame.
SpriteFrame:
  call SetSprites
  call WaitFrame
  jp WaitFrame

Report:
  ld hl, NoSprites
  call SetSprites
  call DisplayOff
  ld hl, $4000 | (NameTable + (1 * 32 + 2) * 2)
  ld de, TitleText
  call Print
  ld ix, Names
  ld iy, Results
  ld hl, $4000 | (NameTable + (3 * 32 + 2) * 2)
  ld b, Tests
-:
  push bc
  push hl
  ld e, (ix + 0)
  ld d, (ix + 1)
  call Print
  pop hl
  push hl
  ld bc, 14 * 2
  add hl, bc
  ld a, (iy + 0)
  ld de, NotRunText
  cp 1
  jr nz, +
  ld de, PassText
+:
  cp 2
  jr nz, +
  ld de, FailText
+:
  call Print
  pop hl
  ld bc, 2 * 64
  add hl, bc
  inc ix
  inc ix
  inc iy
  pop bc
  djnz -

  ld hl, $4000 | (NameTable + 22 * 2)
  call Ruler
  ld hl, $4000 | (NameTable + 25 * 2)
  call Ruler

  ld a, 8
  ld b, 8
  call SetReg
  ld a, 8
  ld b, 9
  call SetReg
  ld a, $e6
  ld b, 0
  call SetReg
  call DisplayOn
  ld a, $a5
  ld (Done), a
Finished:
  halt
  jr Finished

; Registers 0-10: mode 4, display off, no interrupts, name table $3800, sprites $3F00 with their
; tiles from $0000, backdrop sprite colour 0, no scroll, line counter $FF.
VdpRegs:
  .db $06, $80, $ff, $ff, $ff, $ff, $fb, $00, $00, $00, $ff
VdpRegsEnd:

FrameIrqWant:
  .db $c1, $c1
LineIrqWant:
  .db $1f, $3f, $5f, $7f, $9f, $bf

NoSprites:   ; one sprite, off the bottom (Y $C0 + 1 = line 193)
  .db 1, $c0, 0
NineSprites: ; on lines 100-107, 16 pixels apart
  .db 9, 99, 99, 99, 99, 99, 99, 99, 99, 99
  .db 8, 24, 40, 56, 72, 88, 104, 120, 136
EightSprites:
  .db 8, 99, 99, 99, 99, 99, 99, 99, 99
  .db 8, 24, 40, 56, 72, 88, 104, 120
TwoSprites:  ; (40, 100) and (44, 104): 4 x 4 pixels overlap
  .db 2, 99, 103
  .db 40, 44

Names:
  .dw Name0, Name1, Name2, Name3, Name4, Name5, Name6
Name0: .db "V COUNTER", 0
Name1: .db "FRAME IRQ", 0
Name2: .db "LINE IRQ", 0
Name3: .db "OVERFLOW 9", 0
Name4: .db "NO OVERFLOW 8", 0
Name5: .db "COLLISION", 0
Name6: .db "NO COLLISION", 0
TitleText:  .db "CHERRY VDP TESTS", 0
PassText:   .db "PASS", 0
FailText:   .db "FAIL", 0
NotRunText: .db "----", 0

.include "assets.inc"
