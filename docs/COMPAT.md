# Compatibility

Every test and title checked, with its result. Each failure states its cause. Goldens live in
`tests/golden.toml` (test ROMs) and `tests/compat.toml` (titles, with xxh3 frame checkpoints); a
golden is pinned only after its PNG has been reviewed.

**Summary (2026-10-12, M2 done):** the Z80 passes every SingleStepTests case and both
exercisers. FluBBa's SMS VDP Test: 50 of 55 checks pass; the five left are cycle-exact H count
measurements of the IRQs and the INT, COL and OVR flags (below). Cherry's own vdptest.sms passes
all 7 of its checks.
All eight exit titles load (sha1, header, system) and run. The M2 goldens are pinned (reviewed
and approved): hello, vdptest, FluBBa's three pages (misc and sprites marked to change at
M7) and the Alex Kidd, Sonic (SMS) and Sonic (GG) title screens. Micro Machines needs the Codemasters mapper
(M5) and shows a blank screen.

## Z80

| Suite | Result | Notes |
|---|---|---|
| SingleStepTests/z80 v1 @ ebe1875 | 1,604,000 / 1,604,000 | all 1604 files, all 1000 cases each: every register, WZ, Q, P, EI, IFFs, IM, RAM, I/O writes and the T-state count |
| zexdoc | 67 / 67 OK | 5,764,169,746 instructions, CP/M shim |
| zexall | 67 / 67 OK | undocumented flags included |

**Documented exclusions:** the SST cases' per-T-state bus pins (`cycles`: address, data, and the
r/w/m/i strobes) are not compared; only their count is. Cherry ticks the bus once per bus cycle,
with the access at a fixed T-state in it (`cpu/z80/mod.rs`): an opcode fetch at T3 of 4, memory
reads and writes at T3 of 3, I/O at T4 of 4. SST does not cover interrupt acceptance; the unit
tests in `cpu/z80/tests.rs` do (IM 1 after the EI delay and HALT: 13 T; NMI: 11 T, IFF2 kept).

IM 0 executes only RST opcodes from the bus (all the SMS and GG drive, FFh = RST 38h).

## Region

Japan or export is decided in this order: the settings override (frontend, M3), then the file
name's tags (No-Intro / RomM style: a parenthesised list naming only Japan, as `(Japan)`, `(JP)`
or `(J)`, means Japan; `(Japan, USA)` does not decide), then the header's region code (3/5 Japan,
4/6/7 export), else export. Many Japanese SMS carts carry export headers: Phantasy Star (Japan)
says region 4.

## Boot state

No BIOS: `Sms::new` sets what the BIOS would leave. Documented: port 3E = ABh (SMS; "a SMS with
the snail maze BIOS" and "a SMS 2 with Alex Kidd") or A8h (GG; "a Majesco Game Gear"), copied to
C000h (MacDonald, hardware notes 6.); mapper FFFC-FFFF = 00 00 01 02 (the 315-5235's power-up
state, SMS Power! "Mappers"). Cherry's choices, where nothing documents the value: SP = DFF0h,
IM 1, DI, the other Z80 registers 0; VDP registers 36 80 FF FF FF FF FB 00 00 00 FF (Mode 4,
display off, the usual table addresses); RAM otherwise 0. A cart that relies on other BIOS
leftovers gets a note here.

The SMS boots on the 315-5246 (SMS 2) VDP: extended heights on, no 315-5124 quirks. The
315-5124 (`Chip::Sms1`) is modelled for Japanese/Mark III use (a settings choice from M3).

## SMS VDP Test (FluBBa, v1.31)

`cherry-test/tests/vdp_test.rs` runs its "SMS VDP Test" (scripted: B1 at the menu, then a button
per page) and reads each check's result byte from RAM (C900h + n - 1). 50 / 55 pass. The result
bytes are preset to EEh before the run, so a check that never ran cannot pass: until 2026-10-12
the script stopped before the sprite page ran and zeroed RAM read as 20 / 20 there (reported 52 /
55; the real count then was 50 / 55).

| Page | Result |
|---|---|
| data (1-19) | 19 / 19 |
| misc (21-36) | 13 / 16 |
| sprites (41-60) | 18 / 20 |

Known failures (the test's `KNOWN_FAILING`, which may only shrink):

| # | Check | Cause |
|---|---|---|
| 32 | Frame IRQ HCount | expects H count 82h / 84h latched right after the frame IRQ's HALT wake-up; Cherry is off by a count. The IRQ is raised at F3h and the Z80 takes it at an instruction boundary; where within the last T-state /INT is sampled, and where within an I/O cycle the port write latches TH, are not modelled to the cycle |
| 34 | Line IRQ HCount | the same measurement for a line IRQ |
| 35 | VINT flag HCount | reads the status register at H count F4h (flag clear) and F5h (set); the read's sampling point within the IN cycle decides it |
| 52 | Spr col correct HC | syncs to the line through the TH latch (a 229-cycle loop drifting one cycle a line until the latched H count is F1h), then reads the status at H count 47h (COL clear) and one step later (set) for colliding pixels at X 83h: the same OUT-latch and IN-sampling points as 32-35 |
| 60 | Spr ovr correct HC | the same measurement for the OVR flag |

These are M7 ("exact VDP timing"). What is modelled (FluBBa's readme and tables): the H counter
sequence (00h-93h, E9h-FFh, three counts per four CPU cycles), the V counter stepping at F4h, both
IRQs raised at F3h, the INT and OVR flags set at F5h, COL at the colliding pixel, the H counter latched on a TH rising edge only, sprites evaluated for each line as it begins
(collisions also in the borders, overflow also with the display off, overflow never in the
borders).

## Own test ROMs

| ROM | Result | Notes |
|---|---|---|
| `hello.sms` (app golden) | PASS | reaches MainLoop (0070h) on HALT with one frame interrupt a frame (`own_roms.rs`); Init's byte-at-a-time VRAM clear takes about 11 frames. Golden review at M2 |
| `vdptest.sms` (VDP) | 7 / 7 | self-checking (`own_roms.rs` reads its results at C100h): V counter steps over a frame (+1, DAh to D5h, 262 steps), the frame IRQ at V count C1h, the line IRQ (register 10 = 31) at 1Fh 3Fh 5Fh 7Fh 9Fh BFh and no more, OVR with 9 sprites on a line and not 8, COL with overlapping sprites and not side by side. Its report screen shows the scroll locks (top two rows unshifted, right eight columns unscrolled); golden review at M2 |
| `psgtest.sms` (PSG) | PASS | tone 0 at 0FEh, full volume (`audio.rs`): 440.4 Hz ±3 at the full-volume level (a quarter of full scale), both sides alike, and exactly the emulated time's worth of 44.1 kHz samples |

## Sound (M4)

The SN76489 runs at the CPU clock / 16, stepped with the bus clock; its output is box-filtered
to 44.1 kHz and DC-blocked (the chip's output is unipolar). Psg unit tests cover the latch and
data bytes (a data byte after a volume or noise latch is honoured), tone toggling, tone values 0
and 1 held high (sample playback relies on it), the white-noise taps, the GG stereo port (06h,
GG only; the SMS 2 ignores it) and the sample count. Spectrograms of Sonic (SMS and GG) and
Phantasy Star show clean harmonic notes, rests and the SEGA jingle.

## Titles

sha1-checked against `CHERRY_ROMS/<system>/MANIFEST`; product and region codes pinned in
`tests/compat.toml`. Pinned title screens (M2, reviewed): Alex Kidd frame 480, Sonic (SMS) 240,
Sonic (GG) 480 (the GG window).

M3 (scripted, `tests/inputs`; hashes pinned after review of 8b2f999):
- **Alex Kidd** plays: button 1 at the title, then walking right, jumping and punching through
  level 1 (`alex-kidd-play.toml`, frame 1300). `cherry --bench 3600`: about 3,000 fps (50× full
  speed), p99 0.39 ms a frame; the window runs paced at 60 fps.
- **Phantasy Star** saves, powers off and Continues: START, the opening, the field menu's SAVE
  in Camineet (button 2 confirms), game 1, YES, the name "A", END (`phantasy-star-save.toml`,
  frame 4200); then a fresh power-on with only that run's battery RAM, CONTINUE, YES, game 1
  (`phantasy-star-continue.toml`): "CONTINUING GAME 1." and Alis in Camineet where she saved
  (frame 1300). The same input without the battery RAM must end elsewhere (compat.rs checks it).

| Title | System | Header | M0 (600 frames, no input) |
|---|---|---|---|
| Alex Kidd in Miracle World (Rev 1) | SMS | 5067 v1, region 4 | attract demo running |
| Sonic The Hedgehog | SMS | 7076, region 4 | runs |
| Phantasy Star (Rev A) | SMS | 9500 v3, region 4 | title screen (START / CONTINUE) |
| Phantasy Star (Japan), the M4 FM title | SMS | 9500 v0, region 4 (says export; the file name's "(JP)" makes it Japan) | runs |
| Wonder Boy III: The Dragon's Trap | SMS | 7026, region 4 | runs |
| Micro Machines (Europe) | SMS | product 0, region 4 | blank: Codemasters mapper (M5) |
| Sonic The Hedgehog (Japan, USA) | GG | 2408, region 6 | title screen |
| Columns (Rev 2) | GG | 2201, region 6 | title screen |
| Shining Force: The Sword of Hajya | GG | 2524, region 7 | intro text |
