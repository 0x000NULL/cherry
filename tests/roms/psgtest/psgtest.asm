; psgtest.sms: Cherry's PSG check (MIT). Silences the four channels, sets tone 0 to 0FEh (440.4 Hz
; at 3.579545 MHz: clock / (2 x 16 x 254)) at full volume through port 7Fh, then halts with
; interrupts off. cherry-test/tests/audio.rs measures the pitch and level of what it hears.
;
; Build: scripts/build-test-roms.ps1 (or .sh).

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

.define PSG $7f

.bank 0 slot 0
.orga $0000
  di
  im 1
  ld sp, $dff0
  ld hl, PsgData
  ld b, PsgDataEnd - PsgData
  ld c, PSG
  otir
Forever:
  halt
  jr Forever

PsgData:
  .db $9f, $bf, $df, $ff  ; volumes 0-3 off
  .db $8e, $0f            ; tone 0: latch low 4 bits Eh, data high 6 bits 0Fh = 0FEh
  .db $90                 ; volume 0: full
PsgDataEnd:
